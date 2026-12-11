//! Scene deformers: a plugin's WGSL that skins a geometry's vertices in
//! place of the four-joint linear blend (`scene_skin.wgsl`), assembled
//! with Celesta's declarations before it and the skinning pass's entry
//! point after, and checked as a material is (`scene_material.rs`).

use crate::wgsl;
pub(crate) use celesta_plugin::scene::{MAX_DEFORMER_STREAMS, MAX_SHADER_BYTES};
use std::fmt::Write as _;

const PRELUDE: &str = include_str!("scene_deform_prelude.wgsl");
const ENTRY: &str = include_str!("scene_deform_entry.wgsl");

/// Follows errors in Celesta's code around a deformer.
const HINT: &str = "(a deformer defines `fn deform(vertex: DeformVertex) -> Deformed`)";

/// The resources the deformer's prelude binds.
const RESOURCES: [&str; 9] = [
    "celesta_positions",
    "celesta_normals",
    "celesta_tangents",
    "celesta_skin_vertices",
    "celesta_morph_positions",
    "celesta_morph_normals",
    "celesta_skinned",
    "celesta_frame",
    "celesta_params",
];

/// A geometry's skin vertex as a deformer that reads `streams` streams
/// finds it: the joints and weights, then the streams.
fn skin_vertex(streams: u32) -> String {
    let fields: String = (0..streams)
        .map(|stream| format!("    stream{stream}: vec4<f32>,\n"))
        .collect();
    let list = (0..MAX_DEFORMER_STREAMS as u32)
        .map(|stream| {
            if stream < streams {
                format!("vertex.stream{stream}")
            } else {
                "vec4<f32>(0.0)".to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "struct CelestaSkinVertex {{
    joints: vec4<u32>,
    weights: vec4<f32>,
{fields}}};

fn celesta_streams(vertex: CelestaSkinVertex) -> array<vec4<f32>, {max}> {{
    return array<vec4<f32>, {max}>({list});
}}

",
        max = MAX_DEFORMER_STREAMS
    )
}

/// Assembles and checks a deformer's `wgsl` that reads `streams` streams,
/// or says why it breaks the interface. CPU only.
pub(crate) fn check_deformer(wgsl: &str, streams: u32) -> Result<naga::Module, String> {
    if wgsl.len() > MAX_SHADER_BYTES {
        return Err(format!(
            "is {} bytes of WGSL, more than {MAX_SHADER_BYTES}",
            wgsl.len()
        ));
    }
    if streams as usize > MAX_DEFORMER_STREAMS {
        return Err(format!(
            "reads {streams} streams, more than {MAX_DEFORMER_STREAMS}"
        ));
    }
    let mut code = skin_vertex(streams);
    code.push_str(PRELUDE);
    code.push('\n');
    let start = code.len();
    code.push_str(wgsl);
    let author = start..code.len();
    let locate =
        |at: Option<usize>, message: String| wgsl::locate(&code, &author, at, message, HINT, HINT);
    // As for a material: a redeclared built-in would change what Celesta's
    // code around the deformer calls.
    let shadows = |at: usize, name: &str| {
        Err(locate(
            Some(at),
            format!(
                "declares `{name}`, which WGSL predeclares; a deformer cannot redeclare WGSL's built-in functions and types"
            ),
        ))
    };
    for (offset, name) in wgsl::module_declarations(wgsl) {
        if wgsl::predeclared(name) {
            return shadows(author.start + offset, name);
        }
    }
    let parse = |code: &str| {
        naga::front::wgsl::parse_str(code)
            .map_err(|error| locate(wgsl::parse_error_at(&error), error.message().to_owned()))
    };
    // The deformer's code with the prelude stands alone: the entry point
    // calls into it, not the other way round.
    let alone = parse(&code)?;
    wgsl::check_declarations(
        &alone,
        &code,
        &author,
        &wgsl::Rules {
            what: "a deformer",
            prelude_resource: &|name| RESOURCES.contains(&name),
            entry_points: &[],
            instead: "a deformer defines `deform` and Celesta's entry point calls it",
        },
    )?;
    if let Some((handle, constant)) = alone.overrides.iter().next() {
        let at = alone
            .overrides
            .get_span(handle)
            .to_range()
            .map(|range| range.start);
        return Err(locate(
            at,
            format!(
                "declares the override `{}`; a deformer cannot declare pipeline-overridable constants",
                constant.name.as_deref().unwrap_or("")
            ),
        ));
    }
    // Celesta's buffers are not the interface: the deformer's own
    // functions use none of them, in any vertex's place or another draw's.
    for (handle, function) in alone.functions.iter() {
        let own = alone
            .functions
            .get_span(handle)
            .to_range()
            .is_some_and(|range| author.contains(&range.start));
        if !own {
            continue;
        }
        for (expression, used) in function.expressions.iter() {
            if let naga::Expression::GlobalVariable(global) = used {
                let at = function
                    .expressions
                    .get_span(expression)
                    .to_range()
                    .map(|range| range.start);
                return Err(locate(
                    at,
                    format!(
                        "uses `{}`; a deformer reads its vertex, `joint_matrix`, and `linear_blend`, and nothing of Celesta's own",
                        alone.global_variables[*global]
                            .name
                            .as_deref()
                            .unwrap_or("")
                    ),
                ));
            }
        }
    }
    if !alone
        .functions
        .iter()
        .any(|(_, function)| function.name.as_deref() == Some("deform"))
    {
        return Err("defines no `fn deform(vertex: DeformVertex) -> Deformed`".to_owned());
    }
    let mut assembled = code.clone();
    write!(assembled, "\n{ENTRY}").expect("writing to a String cannot fail");
    let module = parse(&assembled)?;
    for (name, at) in wgsl::module_names(&module, &author) {
        if wgsl::predeclared(name) {
            return shadows(at, name);
        }
        if wgsl::reserved(name) {
            return Err(locate(
                Some(at),
                format!("declares `{name}`; names starting with `celesta` belong to Celesta"),
            ));
        }
    }
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::default(),
    )
    .validate(&module)
    .map_err(|error| {
        locate(
            wgsl::validation_error_at(&error),
            wgsl::error_chain(error.as_inner()),
        )
    })?;
    Ok(module)
}

#[cfg(test)]
mod tests {
    use super::check_deformer;

    const BLEND: &str =
        "fn deform(vertex: DeformVertex) -> Deformed {\n    return linear_blend(vertex);\n}\n";

    #[test]
    fn a_deformer_that_calls_linear_blend_is_accepted() {
        let module = check_deformer(BLEND, 0).unwrap();
        assert_eq!(module.entry_points.len(), 1);
        assert_eq!(module.entry_points[0].name, "celesta_main");
        // One that reads its streams and the skin's matrices.
        let twist = "fn deform(vertex: DeformVertex) -> Deformed {
    let moved = joint_matrix(vertex.joints.x) * vec4<f32>(vertex.position + vertex.streams[1].xyz, 1.0);
    return Deformed(moved.xyz * vertex.weights.x, vertex.normal, vertex.tangent.xyz);
}";
        check_deformer(twist, 2).unwrap();
    }

    #[test]
    fn deformers_are_refused_as_materials_are() {
        let refused = |wgsl: &str| check_deformer(wgsl, 0).unwrap_err();
        // A syntax error on the deformer's second line.
        let error = refused(
            "fn deform(vertex: DeformVertex) -> Deformed {\n    return linear_blend(vertex)\n}\n",
        );
        assert!(
            error.starts_with("3:1: ") || error.starts_with("2:"),
            "{error}"
        );
        let error = refused("fn other() {}\n");
        assert!(error.contains("defines no `fn deform"), "{error}");
        let error = refused(&format!(
            "{BLEND}@compute @workgroup_size(1) fn mine() {{}}\n"
        ));
        assert!(error.contains("entry point `mine`"), "{error}");
        let error = refused(&format!(
            "{BLEND}@group(2) @binding(0) var<uniform> mine: vec4<f32>;\n"
        ));
        assert!(error.contains("the resource `mine`"), "{error}");
        let error = refused(&format!("{BLEND}override scale: f32 = 1.0;\n"));
        assert!(error.contains("the override `scale`"), "{error}");
        let error = refused(&format!("{BLEND}fn celesta_mine() {{}}\n"));
        assert!(error.contains("belong to Celesta"), "{error}");
        let error = refused(&format!("{BLEND}fn dot(a: f32) -> f32 {{ return a; }}\n"));
        assert!(error.contains("WGSL predeclares"), "{error}");
        // The wrong signature is an error in Celesta's call of it.
        let error = refused(
            "fn deform(vertex: DeformVertex) -> vec3<f32> {\n    return vertex.position;\n}\n",
        );
        assert!(error.contains("a deformer defines `fn deform"), "{error}");
        let long = format!("{BLEND}// {}\n", "x".repeat(super::MAX_SHADER_BYTES));
        assert!(refused(&long).contains("bytes of WGSL"));
    }

    #[test]
    fn a_deformer_reads_only_what_it_is_given() {
        // Celesta's buffers are not the interface: a deformer gets its
        // vertex, `joint_matrix`, and `linear_blend`.
        let reads = "fn deform(vertex: DeformVertex) -> Deformed {
    let other = celesta_positions[0].xyz;
    return Deformed(other, vertex.normal, vertex.tangent.xyz);
}";
        let refused = |wgsl: &str| check_deformer(wgsl, 0).map(|_| ()).unwrap_err();
        let error = refused(reads);
        assert!(error.starts_with("2:"), "{error}");
        assert!(error.contains("uses `celesta_positions`"), "{error}");
        let writes = "fn deform(vertex: DeformVertex) -> Deformed {
    celesta_skinned[7].position = vec4<f32>(0.0);
    return linear_blend(vertex);
}";
        let error = refused(writes);
        assert!(error.contains("`celesta_skinned`"), "{error}");
        // Through a helper of its own, too.
        let helper = "fn count() -> u32 {
    return celesta_params.counts.x;
}
fn deform(vertex: DeformVertex) -> Deformed {
    return Deformed(vertex.position * f32(count()), vertex.normal, vertex.tangent.xyz);
}";
        let error = refused(helper);
        assert!(error.contains("`celesta_params`"), "{error}");
        // The entry point is Celesta's by name as well.
        let error = refused(&format!("{BLEND}fn celesta_main() {{}}\n"));
        assert!(error.contains("belong to Celesta"), "{error}");
    }

    #[test]
    fn the_stream_count_is_limited() {
        let error = check_deformer(BLEND, 5).unwrap_err();
        assert_eq!(error, "reads 5 streams, more than 4");
        // A stream past the count it states is zero, not an error.
        let reads = "fn deform(vertex: DeformVertex) -> Deformed {
    return Deformed(vertex.position + vertex.streams[3].xyz, vertex.normal, vertex.tangent.xyz);
}";
        check_deformer(reads, 1).unwrap();
    }
}
