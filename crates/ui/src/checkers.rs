use gpui::{Bounds, Corners, Hsla, IntoElement, Styled, canvas, fill, point, px, size};

/// A checkerboard of `color` squares about `cell` wide, filling its parent, whose corners are
/// rounded by `radius`: what shows through a see-through color.
pub fn checkers(cell: f32, radius: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let columns = (width / cell).round().max(1.) as usize;
            let rows = (height / cell).round().max(1.) as usize;
            let (cell_width, cell_height) = (width / columns as f32, height / rows as f32);
            // The parent's corners clip only square, so the corner squares round their own.
            let radius = px(radius.min(cell_width).min(cell_height));
            for row in 0..rows {
                for column in (row % 2..columns).step_by(2) {
                    let (top, bottom) = (row == 0, row == rows - 1);
                    let (left, right) = (column == 0, column == columns - 1);
                    let corner = |at: bool| if at { radius } else { px(0.) };
                    let origin = point(
                        bounds.origin.x + px(column as f32 * cell_width),
                        bounds.origin.y + px(row as f32 * cell_height),
                    );
                    window.paint_quad(
                        fill(
                            Bounds::new(origin, size(px(cell_width), px(cell_height))),
                            color,
                        )
                        .corner_radii(Corners {
                            top_left: corner(top && left),
                            top_right: corner(top && right),
                            bottom_right: corner(bottom && right),
                            bottom_left: corner(bottom && left),
                        }),
                    );
                }
            }
        },
    )
    .absolute()
    .size_full()
}
