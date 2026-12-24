//! One of Chessy's pictures as a grid of triangles, bent by her rig (`Mesh`, `LidMesh`, `ChessyMesh.kt`).

use neue_core::ai::chessy::chessy_pack::Pic;
use skia_safe::{BlendMode, Canvas, Color, Point, Vertices, vertices::VertexMode};

use super::pictures::Sized;

/// Sheet pixels a cell spans at its finest: fine enough for the turn's curve drawn large (`CELL`).
pub const CELL: f32 = 24.0;
/// About how many of the screen's pixels a cell is a side (`ON_SCREEN`).
const ON_SCREEN: f32 = 8.0;
/// The sizes a cell comes in, so the grids are shared (`STEPS`).
const STEPS: [f32; 5] = [CELL, 32.0, 48.0, 64.0, 96.0];
/// How many rows a half-lid has (`LidMesh.ROWS`).
pub const LID_ROWS: usize = 4;

/// The cell for a drawing at `scale` screen pixels a sheet pixel (`cellFor`).
pub fn cell_for(scale: f32) -> f32 {
    let want = if scale > 0.0 { ON_SCREEN / scale } else { CELL };
    STEPS.into_iter().rfind(|step| *step <= want).unwrap_or(CELL)
}

/// How many cells of `cell` a side of `long` is cut into.
fn cells(long: i32, cell: f32) -> usize {
    ((long as f32 / cell).ceil() as usize).max(2)
}

/// Two triangles a cell of a grid `across` by `down`.
fn triangles(across: usize, down: usize) -> Vec<u16> {
    let mut out = Vec::with_capacity(across * down * 6);
    for j in 0..down {
        for i in 0..across {
            let a = (j * (across + 1) + i) as u16;
            let below = a + across as u16 + 1;
            out.extend([a, a + 1, below, a + 1, below + 1, below]);
        }
    }
    out
}

/// A picture's grid: where each corner samples it, where that is on her sheet, and the triangles.
pub struct Mesh {
    texs: Vec<Point>,
    sheet: Vec<(f32, f32)>,
    indices: Vec<u16>,
}

impl Mesh {
    pub fn new(p: &Pic, cell: f32) -> Self {
        let (across, down) = (cells(p.w, cell), cells(p.h, cell));
        let mut texs = Vec::with_capacity((across + 1) * (down + 1));
        for j in 0..=down {
            for i in 0..=across {
                texs.push(Point::new(p.w as f32 * i as f32 / across as f32, p.h as f32 * j as f32 / down as f32));
            }
        }
        let sheet = texs.iter().map(|t| (p.x as f32 + t.x, p.y as f32 + t.y)).collect();
        Mesh { texs, sheet, indices: triangles(across, down) }
    }

    /// Drawn with its picture made ready for the size, `alpha` of it, each corner where `lands` puts it and as light as it says.
    pub fn draw(&self, canvas: &Canvas, of: &Sized, alpha: f32, lands: impl Fn((f32, f32)) -> (Point, f32)) {
        let (at, lit): (Vec<Point>, Vec<Color>) = self.sheet.iter().map(|p| lands(*p)).map(shaded).unzip();
        put(canvas, of, alpha, (&at, &self.texs, &lit, &self.indices));
    }
}

/// A half-lid's picture `p`, a column every `cell`: `row` says, for a place across the sheet and a row's share of the way
/// down, where in the picture it is and where on the sheet it stands.
pub fn lid(
    canvas: &Canvas,
    of: &Sized,
    (p, cell): (&Pic, f32),
    row: impl Fn(f32, f32) -> (f32, f32),
    lands: impl Fn((f32, f32)) -> (Point, f32),
) {
    let across = cells(p.w, cell);
    let (mut at, mut texs, mut lit) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..=LID_ROWS {
        for i in 0..=across {
            let x = p.x as f32 + p.w as f32 * i as f32 / across as f32;
            let (from, stands) = row(x, j as f32);
            texs.push(Point::new(x - p.x as f32, from - p.y as f32));
            let (corner, colour) = shaded(lands((x, stands)));
            at.push(corner);
            lit.push(colour);
        }
    }
    put(canvas, of, 1.0, (&at, &texs, &lit, &triangles(across, LID_ROWS)));
}

/// A corner's light as the grey its picture is multiplied by.
fn shaded((at, light): (Point, f32)) -> (Point, Color) {
    let l = ((light * 255.0) as i32).clamp(0, 255) as u8;
    (at, Color::from_rgb(l, l, l))
}

fn put(canvas: &Canvas, of: &Sized, alpha: f32, (at, texs, lit, indices): (&[Point], &[Point], &[Color], &[u16])) {
    let mut paint = of.paint.clone();
    paint.set_alpha_f(alpha.clamp(0.0, 1.0));
    let texs: Vec<Point> = texs.iter().map(|t| Point::new(t.x * of.by.0, t.y * of.by.1)).collect();
    let made = Vertices::new_copy(VertexMode::Triangles, at, &texs, lit, Some(indices));
    canvas.draw_vertices(&made, BlendMode::Modulate, &paint);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_about_eight_of_the_screens_pixels_and_never_finer_than_her_turn_needs() {
        assert_eq!(
            [2.0, 0.34, 0.25, 0.2, 0.1, 0.08, 0.05, 0.0].map(|d| cell_for(d) as i32),
            [24, 24, 32, 32, 64, 96, 96, 24]
        );
    }

    #[test]
    fn a_grid_covers_its_picture_with_two_triangles_a_cell() {
        let p = Pic { x: 100, y: 40, w: 50, h: 10, file: String::new() };
        let mesh = Mesh::new(&p, 24.0);
        assert_eq!((mesh.texs.len(), mesh.indices.len()), (4 * 3, 3 * 2 * 6), "never fewer than two cells a side");
        assert_eq!((mesh.sheet[0], mesh.sheet[11]), ((100.0, 40.0), (150.0, 50.0)));
        assert!(mesh.indices.iter().all(|i| usize::from(*i) < mesh.texs.len()));
    }

    #[test]
    #[allow(clippy::float_cmp)] // The sizes themselves, never worked out.
    fn a_cell_is_about_eight_pixels_wherever_she_is_drawn() {
        let cells = [(0.0, 24.0), (1.0, 24.0), (0.26, 24.0), (0.25, 32.0), (0.17, 32.0), (0.16, 48.0), (0.126, 48.0)];
        let small = [(0.125, 64.0), (0.084, 64.0), (0.083, 96.0), (0.01, 96.0)];
        for (scale, cell) in cells.into_iter().chain(small) {
            assert_eq!(cell_for(scale), cell, "at {scale}");
        }
    }
}
