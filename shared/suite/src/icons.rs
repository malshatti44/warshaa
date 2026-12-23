//! The bar's icons, drawn with lines so they are sharp at any size and need no font.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    New,
    Open,
    Save,
    Export,
    Assistant,
    Apps,
    Close,
    Clock,
    Send,
    Back,
}

/// Paint `icon` centred in `r`; `size` is the side of its square.
pub fn paint(p: &Painter, r: Rect, icon: Icon, size: f32, color: Color32) {
    let s = size / 16.0;
    let o = r.center() - vec2(8.0, 8.0) * s;
    let at = |x: f32, y: f32| -> Pos2 { o + vec2(x, y) * s };
    let stroke = Stroke::new((1.35 * s).max(1.0), color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    };
    let closed = |pts: &[(f32, f32)]| {
        p.add(Shape::closed_line(pts.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    };
    match icon {
        Icon::Home => {
            line(&[(1.5, 8.0), (8.0, 2.0), (14.5, 8.0)]);
            line(&[(3.5, 6.8), (3.5, 14.0), (12.5, 14.0), (12.5, 6.8)]);
            line(&[(6.6, 14.0), (6.6, 10.0), (9.4, 10.0), (9.4, 14.0)]);
        }
        Icon::New => {
            line(&[(8.0, 2.5), (8.0, 13.5)]);
            line(&[(2.5, 8.0), (13.5, 8.0)]);
        }
        Icon::Open => {
            closed(&[(1.5, 3.5), (6.2, 3.5), (7.8, 5.3), (14.5, 5.3), (14.5, 13.0), (1.5, 13.0)]);
            line(&[(1.5, 7.6), (14.5, 7.6)]);
        }
        Icon::Save => {
            closed(&[(2.5, 2.5), (11.2, 2.5), (13.5, 4.8), (13.5, 13.5), (2.5, 13.5)]);
            line(&[(5.2, 2.5), (5.2, 6.0), (10.2, 6.0), (10.2, 2.5)]);
            line(&[(4.8, 13.5), (4.8, 9.2), (11.2, 9.2), (11.2, 13.5)]);
        }
        Icon::Export => {
            line(&[(8.0, 10.0), (8.0, 2.0)]);
            line(&[(4.8, 5.2), (8.0, 2.0), (11.2, 5.2)]);
            line(&[(2.5, 8.8), (2.5, 13.8), (13.5, 13.8), (13.5, 8.8)]);
        }
        Icon::Assistant => {
            star(p, at(6.8, 8.8), 6.2 * s, color);
            star(p, at(12.8, 3.4), 2.9 * s, color);
        }
        Icon::Apps => {
            for (x, y) in [(3.0, 3.0), (8.0, 3.0), (13.0, 3.0), (3.0, 8.0), (8.0, 8.0), (13.0, 8.0), (3.0, 13.0), (8.0, 13.0), (13.0, 13.0)] {
                p.circle_filled(at(x, y), 1.55 * s, color);
            }
        }
        Icon::Close => {
            line(&[(4.0, 4.0), (12.0, 12.0)]);
            line(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::Clock => {
            p.circle_stroke(at(8.0, 8.0), 6.2 * s, stroke);
            line(&[(8.0, 4.4), (8.0, 8.2), (10.6, 9.8)]);
        }
        Icon::Send => {
            line(&[(2.0, 8.0), (13.6, 8.0)]);
            line(&[(9.6, 4.0), (13.6, 8.0), (9.6, 12.0)]);
        }
        Icon::Back => {
            line(&[(14.0, 8.0), (2.4, 8.0)]);
            line(&[(6.4, 4.0), (2.4, 8.0), (6.4, 12.0)]);
        }
    }
}

/// A four-pointed star.
fn star(p: &Painter, c: Pos2, r: f32, color: Color32) {
    let k = 0.30 * r;
    // Two thin diamonds: each is convex, which the tessellator needs.
    p.add(Shape::convex_polygon(vec![pos2(c.x, c.y - r), pos2(c.x + k, c.y), pos2(c.x, c.y + r), pos2(c.x - k, c.y)], color, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![pos2(c.x - r, c.y), pos2(c.x, c.y - k), pos2(c.x + r, c.y), pos2(c.x, c.y + k)], color, Stroke::NONE));
}
