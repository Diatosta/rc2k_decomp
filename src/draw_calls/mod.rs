//! The layer of calls the 3D code makes (render states, textures, fans) and the recorder that
//! turns them into `render::CommandList`s for a renderer.
//!
//! Every vertex comes transformed and lit (`fans::Vertex`): the layer only rasterises. The
//! standalone program draws what is noted with the renderers in `render/`.
//!
//! - `states`: the render states and the current texture each drawing part keeps, and the scene's
//!   beginning and end.
//! - `fans`: the polygons, strips and triangle lists the game draws, noted per drawing part and
//!   handed on at a flush.
//! - `texture_store`: the textures' records, their levels' memory, locking and loading.
//! - `handles`: the graphics owner's tables as the drawing threads and the platform's callbacks
//!   reach them.

pub(crate) mod fans;
pub(crate) mod handles;
pub(crate) mod owner;
mod settings_store;
pub(crate) mod states;
pub(crate) mod texture_store;
