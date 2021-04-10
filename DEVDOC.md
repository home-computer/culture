# Culture

## To-do

- [x] Dynamically link dependencies
- [x] Cameras
- [x] Vertex Indexing
- [x] Transforms
- [x] Instancing
- [ ] depth buffer
- [ ] dear imgui/egui integration
- [ ] Normal maps
- [ ] ecs `:(`
  - [ ] archetypes
  - [ ] queries
  - [ ] fn systems

## To-do later

- [ ] optimize buffer maps
- [ ] improve Z buffer precision

## design-doc

### Features

- [ ] Gooch shading
- [ ] Blinn-Phong shading
- [ ] Toon shading
- [ ] PBR shading
- [ ] Camera space transforms
- [ ] Forward rendering
- [ ] Deferred rendering
- [ ] Clustured forward rendering

## dev-log

### Camra translation is ignored

I tried using the glam builtin `look_at` method. I tried writing my own. I went line by line through all the lines of code I've written so far. I tried a lot of things but no matter what I do, the view matrix doesn't consider the blasted camera translation.

The rotation works alright.

===

Turns out, the cam's world xform inversed gives you it's view matrix. Doesn't fix the bug though.

===

Well, I'm giving up on this for now. And since, to avoid precision errors, I'm translating models respective to the camera before calculating their single precision model matrix, the bug is hidden. I'm convinced the bug is elsewhere (not in the view matrices) and I'm sure it'll rear its head again. Hopefully it'll give me enough context to squash it then.

