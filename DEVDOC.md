# Culture

## To-do

- [x] Dynamically link dependencies
- [ ] ecs `:(`
  - [ ] archetypes
  - [ ] queries
  - [ ] fn systems
- [x] Cameras
- [x] Vertex Indexing
- [x] Transforms
- [x] Instancing
- [x] depth buffer
- [ ] egui integration
    - [ ] move to wgsl
- [x] lights
  - [x] directional 
  - [x] omni 
  - [x] spot
- [ ] Normal maps
- [ ] Material system

- [ ] Use Events bundled with bevy_ecs

## To-do later

- [ ] optimize buffer maps
- [ ] improve Z buffer precision
- [ ] light recipient culling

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

### Rubber duck

## dev-log

### Bug: Camra translation is ignored

I tried using the glam builtin `look_at` method. I tried writing my own. I went line by line through all the lines of code I've written so far. I tried a lot of things but no matter what I do, the view matrix doesn't consider the blasted camera translation.

The rotation works alright.

===

Turns out, the cam's world xform inversed gives you it's view matrix. Doesn't fix the bug though.

===

Well, I'm giving up on this for now. And since, to avoid precision errors, I'm translating models respective to the camera before calculating their single precision model matrix, the bug is hidden. I'm convinced the bug is elsewhere (not in the view matrices) and I'm sure it'll rear its head again. Hopefully it'll give me enough context to squash it then.

### Bug: Depth value is 1

Hello there. I've been struggling with this one for four days now, or is it five? Anyways, the depth value i.e. Z in Normalized Device Coords is 1 (Z and W are equal after projection). And thus, nothing renders (it get s clipped)....HA HA!! While in the middle of writing this paragraph, I fuckin SOLVED ITT! Maan, rubber duck fuck yeahhh. So, apparently, you can't set your znear to 0 for perspective projection. FUckk.
<https://computergraphics.stackexchange.com/questions/5116/how-am-i-able-to-perform-perspective-projection-without-a-near-plane>
<https://www.reedbeta.com/blog/depth-precision-visualized/>


### Bug: Text not visible on EGUI integration

I tried to port <https://github.com/hasenback/egui_wgpu_integration> and <https://github.com/hasenback/egui_winit_platform> the a few days ago. Shit went wrong and I'm going to ignore it for now.

Rubber duck, right.

For some reason, the text's invisble. When making egui windows, the background and it's shadow is visible but the rest of the contents along with it's fill color is not visible. I disabled backface culling, I checked it in renderdoc (the meshes are being sent correctly), I went over the code multiple times to no avail. Maybe I should try asking for help.

This issue has resolved itself after recent updates to...if I'm not mitaken, `wgpu`.

### Material system

#### Parameters

* Render Pipelines: A compiled pipeline object that's made up of shaders. Will need a way to dynamically assemble shaders.
* Materials: Shader inputs that vary per entity.
* Transforms
* Instance buffers
* Meshes
* Transparency
* Render passes

#### Challenges

How best to arrange data in the instance buffer for minimal draw call. 

We'll need a way to map materials to pipelines.

Transparency and other material variables that might require a different pass need to be considered.

Over-engineering.

#### Attempt One

##### Instance buffer

Assume mesh count > material count.

Currently, using a single universal instance buffer. Using one per material, we could optmize by only updating buffers that have been dirtied (though since camera movement affects instance xforms due to camera space xforms, gains aren't as impressive).

### Bug: MSAA ruins egui shadows and clear color

The clear color looks about twice darker and the drop shadows look inverted. Mainly because the area they cover carries the original clear color which is about half as light as what's visible with MSAA turned one. It's probably messing with other colors in the frame, I can't tell.

At further inspection, it looks like the EGUI portions of the frame are rendering the clear color correctly. The reason the shadows seems affected is because the EGUI pass doesn't have any clear color and thus doesn't touch pixels it's not drawing in.

### Rendering is too coupled with the asset pipeline

The instancing and the material modules depend way too much on AssetIds and such. We really ought to watch out on this one.
