## 2026-12-31: Apple's compiler refuses a shader table of structs that hold a vector (#4745)

- **A shader can draw in the browser and still be refused by Apple's own compiler.** #4580 made the crop table an array of a struct with a
  `vec3f` in it. Outside the browser on a Mac the whole ground shader then failed with "cannot have global constructors", so every native
  drawing test there failed. Tables of plain numbers and vectors compile. `tables_hold_plain_numbers_and_vectors_only` in `ground.rs` checks this without a Mac.
