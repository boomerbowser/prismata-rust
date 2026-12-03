# prismata-scene

Prismata Rust's paint model (design 01 §2.1, design 02 §3): one frame's paint as an immutable display list. Material surfaces are first-class nodes, and the scene derives the strata it composites in. It has no GPU types; `prismata-render` draws it.

- **Surfaces.** A surface carries a recipe from core's `surface-recipes.json` by reference, either a record or one of its parts. It also carries its form (it opens a stratum, or it is drawn nested inside one) and the branch in force (the fallback, the fidelity tier and the atmosphere style).
- **Resin never contains Resin.** This is enforced when a surface is built. A Resin plane cannot open inside the stratum another Resin plane opened; draw it nested instead.
- **Content.** Shapes (rounded rectangles and paths), shaped text runs, images, external textures (video frames), and hit regions.
- **The debug form.** `Display` writes the scene as text and `Scene::parse` reads it back to an equal scene. Reading goes through the same constructors, so text cannot make a scene that code could not.

`no_std` with `alloc`; no unsafe code.
