use crate::errors::BadInput;

/// The polygon of `view` in the vertex buffer dumped to the log (`scene::log_bad_polygon`).
pub fn show_bad_polygon(
    view: &crate::race::view_scratch::ViewScratch,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    screen: &crate::memory::session::Screen,
) -> Result<(), BadInput> {
    crate::scene::log_bad_polygon::log_bad_polygon(view, screen, &buffer.read()[..])
}
