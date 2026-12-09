# MMD plugin physics spikes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Decide, with measurements, whether vendored Bullet with a cache reset at every checkpoint is the MMD plugin's physics: exact resume, cost per step, and how the resets and the step size look.

**Architecture:** The new repository `celesta-studio/celesta-plugin-mmd` starts as the physics core alone: Bullet 3.25 vendored and built by `cc`, a small C API of the plugin's own, a safe Rust wrapper, and a checkpointed stepper. Spikes 1 (exact resume) and 3 (cost) run on bodies the tests build themselves and need no model, no download, and no Celesta change. Spike 2 (the look) needs a real model drawn, so it comes after the plugin's parsers, skeleton, and a first material, in the plugin's own plan.

**Tech Stack:** Rust (edition as Celesta's), `cc`, Bullet 3.25 (C++, zlib licence), GitHub Actions on Linux, macOS, and Windows.

**Spec:** `docs/superpowers/specs/2026-12-09-mmd-plugin-design.md` in the Celesta repository: "Physics", "Spikes, before the physics is planned in detail", "Repository".

## Global Constraints

- Repository layout as the Inochi2D plugin's: one Rust package with an empty `[workspace]`, `plugin.json`, `js/` later. Licence MIT OR Apache-2.0; Bullet's zlib licence text and an altered-source notice beside the vendored sources; a MIT notice for the one-line 6DOF correction taken from babylon-mmd.
- Only the Bullet sources the plugin compiles are vendored (LinearMath, BulletCollision, BulletDynamics), unmodified except for patches kept as files under `vendor/patches/` and listed in `vendor/README.md` with the upstream tag and commit.
- For reproducibility: one fixed step per call (`stepSimulation(step, 0, step)`), the scalar constraint solver (no SIMD row solver, no run-time FMA path), deterministic overlapping pairs, floating-point contraction off (`-ffp-contract=off`, `/fp:precise`), no fast-math, no threads.
- World set up as the compatible players set it up: gravity (0, −98, 0) in MMD units, `btGeneric6DofSpringConstraint` with the frame offset off and babylon-mmd's 6DOF correction, stop ERP 0.475, additional damping on, deactivation off, PMX collision groups and masks.
- No model, motion, or texture is committed. These spikes download nothing.
- The plugin pins `celesta-plugin` by git revision later; these spikes do not depend on Celesta at all.
- Commits are never amended. Creating the public repository and pushing to it were agreed for this plugin; the maintainer adds the cloned folder to the session before work starts in it.

## Rulings

- **The spec's "spikes come before any other plugin work" cannot hold for spike 2**, which compares rendered clips of a long-hair and a skirt model: that needs the PMX reader, skeleton, IK, and a material. Order: spike 1 and spike 3 (this plan), then the plugin's minimal runtime, then spike 2, judged by the maintainer. If spike 1 fails, the design returns to the Rust port before any runtime is written; if only spike 2 fails later, the runtime written by then is still needed, and only the physics backend changes.
- **Step sizes measured:** 1/60 and 1/120 s, the two the compatible players use (babylon-mmd's default and saba's). 1/65 is left out unless spike 2 calls for it.

## Review Focus

1. A resume from a checkpoint taken in another process, not only in the same one: the bytes of every body's transform equal the uninterrupted run's.
2. A world with contacts at a checkpoint boundary (bodies resting on each other), not only free-hanging chains: the reset must not let them sink or jump visibly in numbers (bound the per-step position change).
3. Bodies added in a different order produce a different but self-consistent run; the same order produces the same bytes. The order is the model's, and the wrapper must not depend on allocation addresses.
4. A kinematic body moved between steps (a bone driving it) across a checkpoint boundary.
5. NaN or infinite input (a degenerate shape size, a zero mass on a dynamic body) is refused by the wrapper, not passed to Bullet.

---

### Task 1: The repository and the vendored build

**Files:**
- Create: `Cargo.toml`, `build.rs`, `src/lib.rs`, `vendor/bullet3/**` (the three source trees), `vendor/README.md`, `vendor/LICENSE-bullet.txt`, `LICENSE-MIT`, `LICENSE-APACHE`, `README.md`, `.github/workflows/ci.yml`, `.gitignore`

**Interfaces:**
- Produces: a crate `celesta-plugin-mmd` whose `build.rs` compiles Bullet and `src/physics/api.cpp` into one static library with the flags of Global Constraints, on the three targets.

- [ ] **Step 1:** Create the public repository and clone it; the maintainer adds the folder to the session.
- [ ] **Step 2: Write the failing test** `tests/build.rs::bullet_links`: calls `physics::bullet_version()` and expects `325`.
- [ ] **Step 3: Run** `cargo test bullet_links` — Expected: FAIL (no such function).
- [ ] **Step 4:** Vendor the sources at the 3.25 tag, write `build.rs` (`cc::Build`, C++11, the include root, every `.cpp` of the three trees, the flags), and `bullet_version` over `btGetVersion()`.
- [ ] **Step 5: Run** `cargo test bullet_links` — Expected: PASS.
- [ ] **Step 6:** CI: build and test on `ubuntu-latest`, `macos-latest`, `windows-latest`.
- [ ] **Step 7: Commit** `chore: vendor Bullet 3.25 and build it`.

### Task 2: The C API and its wrapper

**Files:**
- Create: `src/physics/api.h`, `src/physics/api.cpp`, `src/physics/mod.rs`, `src/physics/world.rs`
- Test: `src/physics/world.rs` (unit tests)

**Interfaces:**
- Produces (Rust):

```rust
pub struct World { /* owns the Bullet world */ }
pub struct BodyId(pub u32);
pub enum Shape { Sphere { radius: f32 }, Box { half: [f32; 3] }, Capsule { radius: f32, height: f32 } }
pub struct BodyDesc { pub shape: Shape, pub mass: f32, pub transform: Transform, pub group: u16, pub mask: u16,
    pub linear_damping: f32, pub angular_damping: f32, pub restitution: f32, pub friction: f32, pub kinematic: bool }
pub struct Transform { pub position: [f32; 3], pub rotation: [f32; 4] }
pub struct SpringDesc { pub a: BodyId, pub b: BodyId, pub frame: Transform,
    pub linear_lower: [f32; 3], pub linear_upper: [f32; 3], pub angular_lower: [f32; 3], pub angular_upper: [f32; 3],
    pub linear_stiffness: [f32; 3], pub angular_stiffness: [f32; 3] }
impl World {
    pub fn new() -> World;
    pub fn add_body(&mut self, body: &BodyDesc) -> Result<BodyId, PhysicsError>;
    pub fn add_spring(&mut self, joint: &SpringDesc) -> Result<(), PhysicsError>;
    pub fn set_kinematic_transform(&mut self, body: BodyId, transform: &Transform);
    pub fn step(&mut self, seconds: f32);           // exactly one fixed step
    pub fn transform(&self, body: BodyId) -> Transform;
    pub fn state(&self) -> Vec<BodyState>;          // transform, linear and angular velocity, per body in order
    pub fn restore(&mut self, state: &[BodyState]); // sets them and clears contact caches and pair order
    pub fn reset_caches(&mut self);                 // what a checkpoint boundary does in every run
}
```

- [ ] **Step 1: Write the failing tests:** `a_body_falls_under_gravity` (after 60 steps of 1/60 s a free sphere is about 49 units lower, within 5%); `a_chain_hangs_from_a_kinematic_body`; `bad_descriptions_are_refused` (Review Focus 5); `collision_groups_are_respected`.
- [ ] **Step 2: Run** `cargo test physics::world` — Expected: FAIL.
- [ ] **Step 3: Implement** the API and wrapper.
- [ ] **Step 4: Run** the same — Expected: PASS.
- [ ] **Step 5: Commit** `feat(physics): a Bullet world behind a C API`.

### Task 3: Spike 1, exact resume

**Files:**
- Create: `src/physics/stepper.rs`, `tests/resume.rs`, `src/bin/spike-resume.rs`

**Interfaces:**
- Produces: `pub const CHECKPOINT_STEPS: u32 = 30;` `Stepper::new(build: impl Fn() -> World) -> Stepper`; `Stepper::run_to(&mut self, step: u32) -> &World` (steps from the nearest checkpoint at or before `step`, resetting caches at every multiple of 30 in every run); `Checkpoint { step: u32, bodies: Vec<BodyState> }` with `to_bytes` and `from_bytes`.
- The test worlds, built by the tests: `hair` (8 chains of 12 capsules on springs under a kinematic head that nods), `skirt` (a ring of 16 chains with cross springs, colliding with two leg capsules), `pile` (boxes resting on a kinematic floor; Review Focus 2).

- [ ] **Step 1: Write the failing tests** in `tests/resume.rs`:
  - `resumed_runs_equal_the_uninterrupted_run`: for each world, 3,000 steps straight, against runs resumed at steps 30, 900, 1,470, and 2,970 from a checkpoint; every body's state compared as bytes at steps 1,500 and 3,000.
  - `a_checkpoint_survives_a_restart` (Review Focus 1): the test runs `spike-resume --write` and `spike-resume --resume` as child processes and compares their output bytes with its own run.
  - `steps_requested_out_of_order_are_the_same_frames`: `run_to(2000)`, then `run_to(500)`, then `run_to(2000)` again.
  - `a_kinematic_move_across_a_boundary_is_exact` (Review Focus 4).
  - `the_reset_does_not_drop_resting_bodies` (Review Focus 2): in `pile`, no body moves more than 0.05 units in the step after a boundary.
- [ ] **Step 2: Run** `cargo test --test resume` — Expected: FAIL (no stepper).
- [ ] **Step 3: Implement** the stepper.
- [ ] **Step 4: Run** `cargo test --test resume` — Expected: PASS on this machine. A failure of bit equality here is the spike's result, not a bug to bend the test around: record which world and step, try the listed causes once (pair order, solver warm start, island order, an uninitialised field in `restore`), and if it still differs, stop and report: the design returns to the Rust port.
- [ ] **Step 5:** Push and read CI: the same tests on Linux, macOS, and Windows. Equality is required within each machine, not across them.
- [ ] **Step 6: Commit** `feat(physics): checkpointed stepping with exact resume`.

### Task 4: Spike 3, cost

**Files:**
- Create: `src/bin/spike-cost.rs`, `docs/spikes.md`

- [ ] **Step 1:** `spike-cost` builds `hair`, `skirt`, and a `heavy` world (300 bodies, 400 springs: the size of a physics-heavy model), runs 3,000 steps at 1/60 and at 1/120 s, and prints for each the median and 99th-percentile time per step, the time of a `restore`, and a checkpoint's size in bytes.
- [ ] **Step 2:** A CI job runs it in release mode on the three runners and uploads the output. Timings from hosted runners are rough; they bound the work budget, they are not a benchmark.
- [ ] **Step 3:** Write `docs/spikes.md`: what spike 1 proved and on which targets, the cost table from CI with how to reproduce it (`cargo run --release --bin spike-cost`), the largest per-step change at a boundary in `pile`, `hair`, and `skirt` with and without resets (numbers for spike 2 to be judged against), and what remains for spike 2.
- [ ] **Step 4: Commit** `docs: physics spike results`.

---

## After the last task

Report to the maintainer: spike 1's result per target, the cost table, and the proposal for the checkpoint interval and the work budget. The plugin's own plan (parsers, skeleton and IK, material, physics on real models, spike 2, component, survey) is written after that, with these numbers in it.
