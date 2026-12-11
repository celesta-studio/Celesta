use crate::compositor::{Compositor, begin_pass, canvas_pipelines};
use crate::effect::PASSES_PER_FILTER;
use crate::error::GpuRenderError;
use crate::occlusion::{OccludedDraw, OccludedPipelines, draw_occluded};
use crate::pipeline::{PipelineKind, create_pipeline};
use crate::plan::{GpuDraw, GpuStep, PreparedDraws, backdrop_size};
use crate::quantize::QuantizeOutput;
use crate::renderer::GpuRenderer;
use crate::texture::{CanvasTexture, canvas_texture};
use crate::types::{GpuRenderTarget, PreviewViewport};
use celesta_composition::Scene;

impl GpuRenderer {
    /// Draws `scene` onto `target` as `encode_draws` does, but onto a canvas
    /// of `canvas_format` first, which `quantizer` then rounds onto `target`
    /// with its dither, as `submit` does for an export. A target the size of
    /// the scene is rounded from the canvas `encode_scene` finishes on.
    pub(crate) fn encode_frame(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        target: GpuRenderTarget<'_>,
        draws: &PreparedDraws,
    ) -> Result<(), GpuRenderError> {
        let size = wgpu::Extent3d {
            width: target.width,
            height: target.height,
            depth_or_array_layers: 1,
        };
        if self
            .target_canvas
            .as_ref()
            .is_none_or(|canvas| canvas.texture.size() != size)
        {
            self.target_canvas = Some(canvas_texture(
                &self.device,
                &self.texture_bind_group_layout,
                self.canvas_format,
                target.width,
                target.height,
            ));
        }
        let canvas = self.target_canvas.clone().expect("created above");
        let frame = if (target.width, target.height) == (scene.width, scene.height) {
            self.encode_scene(encoder, scene, draws, &canvas)?
        } else {
            self.encode_draws(
                encoder,
                scene,
                GpuRenderTarget {
                    view: &canvas.view,
                    format: self.canvas_format,
                    width: target.width,
                    height: target.height,
                },
                draws,
            )?;
            canvas
        };
        self.quantizer
            .ensure_pipeline(&self.device, target.format, QuantizeOutput::Premultiplied);
        self.quantizer.encode(
            encoder,
            &frame,
            target.view,
            target.format,
            QuantizeOutput::Premultiplied,
        );
        Ok(())
    }

    /// Draws `scene` at its own size and returns the canvas the frame
    /// finishes on, for a pass that reads it texel for texel (quantizing or
    /// converting it to YUV): the root canvas for a composited frame, which
    /// spares copying it onto `canvas` first, else `canvas` itself, a
    /// scene-sized canvas of `canvas_format` the layers draw onto.
    pub(crate) fn encode_scene(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        draws: &PreparedDraws,
        canvas: &CanvasTexture,
    ) -> Result<CanvasTexture, GpuRenderError> {
        if draws.composite.is_some() {
            self.encode_composited(encoder, scene, draws);
            return Ok(self.canvas.clone().expect("encode_composited creates it"));
        }
        self.encode_draws(
            encoder,
            scene,
            GpuRenderTarget {
                view: &canvas.view,
                format: self.canvas_format,
                width: scene.width,
                height: scene.height,
            },
            draws,
        )?;
        Ok(canvas.clone())
    }

    pub(crate) fn encode_draws(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        target: GpuRenderTarget<'_>,
        draws: &PreparedDraws,
    ) -> Result<(), GpuRenderError> {
        let viewport =
            PreviewViewport::fit(scene.width, scene.height, target.width, target.height)?;
        let background = self.options.background.as_wgpu();
        if draws.composite.is_some() {
            self.encode_composited(encoder, scene, draws);
        }
        // Without canvases, the layers draw straight onto the target, each
        // run with the pipeline of its kind of content.
        let content = |step: &GpuStep| match step {
            GpuStep::Draw(draw) => draw.content,
            _ => unreachable!("a frame with blend steps is composited"),
        };
        if draws.composite.is_some() {
            self.ensure_pipeline(target.format, PipelineKind::Blit);
        } else {
            for step in &draws.steps {
                self.ensure_pipeline(target.format, PipelineKind::Layer(content(step)));
            }
        }
        let viewport = [viewport.x, viewport.y, viewport.width, viewport.height];
        let view = target.view;
        if let Some(plan) = &draws.composite {
            let mut pass = begin_draws(
                encoder,
                view,
                wgpu::LoadOp::Clear(background),
                viewport,
                draws,
            );
            let canvas = self.canvas.as_ref().expect("encode_composited creates it");
            pass.set_pipeline(&self.pipelines[&(target.format, PipelineKind::Blit)]);
            pass.set_bind_group(0, &canvas.bind_group, &[]);
            pass.draw(0..6, plan.blit_instance..plan.blit_instance + 1);
            return Ok(());
        }
        fn draw_of(step: &GpuStep) -> &GpuDraw {
            let GpuStep::Draw(draw) = step else {
                unreachable!("a frame with blend steps is composited");
            };
            draw
        }
        let occluded = draws.steps.iter().any(|step| draw_of(step).occluded);
        let depth = occluded.then(|| {
            for kind in OccludedPipelines::KINDS {
                self.ensure_pipeline(target.format, kind);
            }
            self.depth_targets
                .view(&self.device, target.width, target.height)
        });
        // One pass for every run of draws between the occluded ones, each
        // of which is a pass of its own.
        let mut load = wgpu::LoadOp::Clear(background);
        let mut steps = draws.steps.iter().map(draw_of).peekable();
        while let Some(draw) = steps.peek() {
            if draw.occluded {
                draw_occluded(
                    encoder,
                    OccludedPipelines {
                        cores: &self.pipelines[&(target.format, PipelineKind::PlainRectCores)],
                        quads: &self.pipelines[&(target.format, PipelineKind::PlainRectOccluded)],
                    },
                    &OccludedDraw {
                        target: target.view,
                        load,
                        depth: depth.as_ref().expect("made for a frame with such a draw"),
                        viewport: Some(viewport),
                        instances: &draws.instances,
                        clips: &draws.clips,
                        texture: &draw.texture.bind_group,
                        range: draw.instances.clone(),
                    },
                );
                steps.next();
            } else {
                let mut pass = begin_draws(encoder, view, load, viewport, draws);
                let mut current = None;
                while let Some(draw) = steps.next_if(|draw| !draw.occluded) {
                    if current != Some(draw.content) {
                        let kind = PipelineKind::Layer(draw.content);
                        pass.set_pipeline(&self.pipelines[&(target.format, kind)]);
                        current = Some(draw.content);
                    }
                    pass.set_bind_group(0, &draw.texture.bind_group, &[]);
                    pass.draw(draw.vertices.clone(), draw.instances.clone());
                }
            }
            load = wgpu::LoadOp::Load;
        }
        if let wgpu::LoadOp::Clear(_) = load {
            drop(begin_draws(encoder, view, load, viewport, draws));
        }
        self.depth_targets.end_frame();
        Ok(())
    }

    /// Draws a frame that uses blend modes, isolated groups, effects or masks
    /// onto the scene-sized root canvas (each group through a canvas of its
    /// own), leaving the result in `self.canvas` for `encode_draws` to copy
    /// onto the target. Canvases hold premultiplied alpha, which is what
    /// source-over blending onto a cleared texture produces.
    pub(crate) fn encode_composited(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        draws: &PreparedDraws,
    ) {
        let format = self.canvas_format;
        let backdrop = backdrop_size(
            &draws.steps,
            (scene.width, scene.height),
            self.max_texture_dimension,
        );
        self.prepare_canvases(scene.width, scene.height, backdrop);
        let kinds = canvas_pipelines(&draws.steps);
        for kind in &kinds {
            self.ensure_pipeline(format, *kind);
        }
        let pipelines = kinds
            .into_iter()
            .map(|kind| (kind, &self.pipelines[&(format, kind)]))
            .collect();
        // Each effect filters its shadow, glow and blur through at most
        // `PASSES_PER_FILTER` passes each.
        let effects = draws
            .steps
            .iter()
            .filter(|step| matches!(step, GpuStep::EndEffect { .. }))
            .count();
        self.effects
            .begin_frame(&self.device, effects * 3 * PASSES_PER_FILTER);
        self.shaders.begin_frame(&self.device);
        let root = self.canvas.clone().expect("prepare_canvases creates it");
        let mut compositor = Compositor {
            device: &self.device,
            texture_layout: &self.texture_bind_group_layout,
            pipelines: &pipelines,
            backdrop: self.backdrop.as_ref().expect("prepare_canvases creates it"),
            draws,
            effects: &mut self.effects,
            shaders: &mut self.shaders,
            masks: &self.masks,
            averages: &self.averages,
            depth_targets: &mut self.depth_targets,
        };
        compositor.draw_canvas(
            encoder,
            &root,
            self.options.background.as_wgpu(),
            &draws.steps,
        );
        self.effects.end_frame(&self.queue);
        self.shaders.end_frame(&self.queue);
        self.depth_targets.end_frame();
    }
}

/// Begins a pass that draws a frame's layers onto `view` through `viewport`
/// (`[x, y, width, height]`).
fn begin_draws<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    viewport: [f32; 4],
    draws: &PreparedDraws,
) -> wgpu::RenderPass<'a> {
    let mut pass = begin_pass(encoder, view, load);
    let [x, y, width, height] = viewport;
    pass.set_viewport(x, y, width, height, 0.0, 1.0);
    pass.set_vertex_buffer(0, draws.instances.slice(..));
    pass.set_bind_group(2, &draws.clips, &[]);
    pass
}

impl GpuRenderer {
    pub(crate) fn ensure_pipeline(&mut self, format: wgpu::TextureFormat, kind: PipelineKind) {
        self.pipelines.entry((format, kind)).or_insert_with(|| {
            let layout = if kind.reads_backdrop() {
                &self.blend_pipeline_layout
            } else {
                &self.pipeline_layout
            };
            create_pipeline(&self.device, layout, &self.shader, format, kind)
        });
    }
}
