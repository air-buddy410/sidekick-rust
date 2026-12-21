//! Menu bar glyph v4 (Sidekick 1.4.5 `MenuBarGlyph.swift`, 22×16 pt), drawn with Core Graphics in
//! the same top-left coordinates. Black + alpha in a template image; the tint belongs to macOS.
use crate::model::{Up, Worker};
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{NSBitmapImageRep, NSImage};
use objc2_core_foundation::{CFRetained, CGFloat, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGBlendMode, CGColorSpace, CGContext,
    CGImageAlphaInfo, CGLineCap, CGLineJoin, kCGColorSpaceSRGB,
};
use objc2_foundation::NSSize;
use std::f64::consts::FRAC_PI_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GLink {
    Tb,
    Other,
    Off,
    Down,
}

/// 1 worker: its own link state; 2–3: down wins, then TB, then dots, else off, plus a count badge
/// (handoff glyph-final §Pemetaan). No workers: TB, as before.
pub fn menu_bar_state(ws: &[Worker]) -> (GLink, usize) {
    let ks: Vec<GLink> = ws
        .iter()
        .map(|w| match w.up() {
            Up::Off => GLink::Off,
            Up::Down => GLink::Down,
            Up::Up if w.path.as_deref() == Some("cable") => GLink::Tb,
            Up::Up => GLink::Other,
        })
        .collect();
    let k = [GLink::Down, GLink::Tb, GLink::Other]
        .into_iter()
        .find(|k| ks.contains(k))
        .or(ks.first().copied());
    k.map_or((GLink::Tb, 1), |k| (k, ks.len().min(3)))
}

const LW: CGFloat = 1.5;
const W: usize = 22;
const H: usize = 16;

fn r(x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat) -> CGRect {
    CGRect::new(CGPoint::new(x, y), CGSize::new(w, h))
}

/// `rr()` of Theme.swift. shortcut: circular corners, not SwiftUI's continuous ones; at 0.5–1 pt
/// radius the difference is under a pixel, redraw with the designer if the glyph ever grows.
fn rr(c: &CGContext, b: CGRect, rad: CGFloat) {
    let (x0, y0, x1, y1) = (
        b.origin.x,
        b.origin.y,
        b.origin.x + b.size.width,
        b.origin.y + b.size.height,
    );
    let c = Some(c);
    CGContext::move_to_point(c, x0 + rad, y0);
    CGContext::add_arc_to_point(c, x1, y0, x1, y1, rad);
    CGContext::add_arc_to_point(c, x1, y1, x0, y1, rad);
    CGContext::add_arc_to_point(c, x0, y1, x0, y0, rad);
    CGContext::add_arc_to_point(c, x0, y0, x1, y0, rad);
    CGContext::close_path(c);
}

fn line(c: &CGContext, p: &[(CGFloat, CGFloat)]) {
    CGContext::move_to_point(Some(c), p[0].0, p[0].1);
    for q in &p[1..] {
        CGContext::add_line_to_point(Some(c), q.0, q.1);
    }
}

fn stroke(c: &CGContext, width: CGFloat, cap: CGLineCap, join: CGLineJoin) {
    CGContext::set_line_width(Some(c), width);
    CGContext::set_line_cap(Some(c), cap);
    CGContext::set_line_join(Some(c), join);
    CGContext::stroke_path(Some(c));
}

/// Half-turn on the right side, as SwiftUI `addArc(-90°, 90°, clockwise: false)` in this space.
fn bend(c: &CGContext, cx: CGFloat, cy: CGFloat) {
    CGContext::add_arc(Some(c), cx, cy, 1.0, -FRAC_PI_2, FRAC_PI_2, 0);
}

/// The bitmap at `scale` (1 = 22×16 px); rows start at the top.
pub(crate) fn draw(k: GLink, count: usize, dim: bool, scale: usize) -> CFRetained<CGContext> {
    // SAFETY: kCGColorSpaceSRGB is an immutable Core Graphics constant.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).expect("sRGB");
    // SAFETY: a null data pointer asks Core Graphics to allocate and own the buffer.
    let c = unsafe {
        CGBitmapContextCreate(
            std::ptr::null_mut(),
            W * scale,
            H * scale,
            8,
            0,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .expect("bitmap context");
    let s = scale as CGFloat;
    let cx = Some(&*c);
    // top-left origin like the SwiftUI Canvas the geometry was written for
    CGContext::translate_ctm(cx, 0.0, (H * scale) as CGFloat);
    CGContext::scale_ctm(cx, s, -s);
    let a = if dim { 0.45 } else { 1.0 };
    let ink = |alpha: CGFloat| {
        CGContext::set_rgb_fill_color(cx, 0.0, 0.0, 0.0, alpha);
        CGContext::set_rgb_stroke_color(cx, 0.0, 0.0, 0.0, alpha);
    };
    ink(a);
    // mini with its LED punched out
    rr(&c, r(0.0, 11.0, 7.0, 5.0), 1.0);
    CGContext::fill_path(cx);
    CGContext::set_blend_mode(cx, CGBlendMode::Clear);
    CGContext::fill_rect(cx, r(5.0, 13.0, 1.0, 1.0));
    CGContext::set_blend_mode(cx, CGBlendMode::Normal);
    // laptop: screen + base, dimmed when the worker is off
    ink(if k == GLink::Off { a * 0.4 } else { a });
    rr(&c, r(13.0 + LW / 2.0, LW / 2.0, 7.0 - LW, 5.0 - LW), 0.5);
    stroke(&c, LW, CGLineCap::Butt, CGLineJoin::Miter);
    rr(&c, r(11.0, 5.0, 11.0, LW), LW / 2.0);
    CGContext::fill_path(cx);
    ink(a);
    let (y_d, x_r, y_top) = (16.0 - LW / 2.0, 11.0 + LW / 2.0, 5.0 + LW - 0.5);
    match k {
        GLink::Off => {}
        GLink::Tb => {
            line(&c, &[(6.0, y_d), (x_r, y_d), (x_r, y_top)]);
            stroke(&c, LW, CGLineCap::Round, CGLineJoin::Miter);
        }
        GLink::Other => {
            for (x, y) in [(9.0, 15.0), (12.0, 15.0), (12.0, 12.0), (12.0, 9.0)] {
                line(&c, &[(x, y), (x, y)]);
            }
            stroke(&c, 2.0, CGLineCap::Round, CGLineJoin::Miter);
        }
        GLink::Down => {
            // R1: stopped ends shortened so 1 clear px separates them from the 2 pt slash
            line(&c, &[(6.0, y_d), (7.5, y_d)]);
            line(&c, &[(x_r, y_top), (x_r, 9.0)]);
            stroke(&c, LW, CGLineCap::Round, CGLineJoin::Miter);
            line(&c, &[(9.75, 12.25), (12.5, 15.0)]);
            stroke(&c, 2.0, CGLineCap::Round, CGLineJoin::Miter);
        }
    }
    // worker-count badge, 7-segment style. ponytail: only digits 2 and 3, the app allows 2–3 workers.
    if count >= 2 {
        let (x, y) = (18.0, 11.0);
        line(&c, &[(x, y + 0.5), (x + 2.5, y + 0.5)]);
        bend(&c, x + 2.5, y + 1.5);
        if count == 2 {
            line(
                &c,
                &[
                    (x + 2.5, y + 2.5),
                    (x + 0.5, y + 2.5),
                    (x + 0.5, y + 4.5),
                    (x + 3.5, y + 4.5),
                ],
            );
        } else {
            CGContext::add_line_to_point(cx, x + 1.0, y + 2.5);
            CGContext::move_to_point(cx, x + 2.5, y + 2.5);
            bend(&c, x + 2.5, y + 3.5);
            CGContext::add_line_to_point(cx, x, y + 4.5);
        }
        stroke(&c, 1.0, CGLineCap::Butt, CGLineJoin::Round);
    }
    c
}

/// Template image of 22×16 pt with 1x and 2x bitmaps (README integration notes); `dim` = checking.
pub fn image(k: GLink, count: usize, dim: bool) -> Retained<NSImage> {
    let img = NSImage::initWithSize(NSImage::alloc(), NSSize::new(W as f64, H as f64));
    for scale in [1, 2] {
        let cg =
            CGBitmapContextCreateImage(Some(&draw(k, count, dim, scale))).expect("glyph image");
        let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg);
        rep.setSize(img.size());
        img.addRepresentation(&rep);
    }
    img.setTemplate(true);
    img
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Status;
    use objc2_core_graphics::{CGBitmapContextGetBytesPerRow, CGBitmapContextGetData};

    /// Alpha of the 2x bitmap at a point (pt, top-left origin).
    fn alpha(c: &CGContext, x: f64, y: f64) -> u8 {
        let (px, py) = ((x * 2.0) as usize, (y * 2.0) as usize);
        let row = CGBitmapContextGetBytesPerRow(Some(c));
        // SAFETY: the context owns a 44×32 RGBA buffer of `row` bytes per row; px < 44, py < 32.
        unsafe { *(CGBitmapContextGetData(Some(c)) as *const u8).add(py * row + px * 4 + 3) }
    }

    #[test]
    fn image_is_a_22x16_template_with_1x_and_2x() {
        for (k, n) in [
            (GLink::Tb, 1),
            (GLink::Other, 2),
            (GLink::Down, 3),
            (GLink::Off, 1),
        ] {
            let g = image(k, n, false);
            assert!(g.isTemplate());
            assert_eq!((g.size().width, g.size().height), (22.0, 16.0));
            let px: Vec<isize> = g.representations().iter().map(|r| r.pixelsWide()).collect();
            assert_eq!(px, [22, 44]);
        }
    }

    #[test]
    fn states_badge_led_and_dim_land_on_the_right_pixels() {
        let tb = draw(GLink::Tb, 1, false, 2);
        assert_eq!(alpha(&tb, 2.0, 13.0), 255, "mini body");
        assert_eq!(alpha(&tb, 5.5, 13.5), 0, "LED is punched out");
        assert_eq!(alpha(&tb, 9.0, 15.25), 255, "cable");
        assert_eq!(alpha(&tb, 19.5, 11.5), 0, "no badge for one worker");
        let dots = draw(GLink::Other, 2, false, 2);
        assert!(alpha(&dots, 12.0, 12.0) > 200, "dot");
        assert_eq!(alpha(&dots, 10.5, 15.0), 0, "gap between dots");
        assert!(alpha(&dots, 19.5, 11.5) > 200, "badge top bar");
        assert!(alpha(&dots, 18.5, 14.0) > 100, "2: lower-left stroke");
        assert!(
            alpha(&draw(GLink::Down, 3, false, 2), 18.5, 14.0) < 50,
            "3 has no lower-left stroke"
        );
        assert!(
            alpha(&draw(GLink::Down, 1, false, 2), 11.0, 13.5) > 200,
            "slash"
        );
        assert_eq!(
            alpha(&draw(GLink::Off, 1, false, 2), 9.0, 15.25),
            0,
            "off: no line"
        );
        let off = alpha(&draw(GLink::Off, 1, false, 2), 16.0, 5.5);
        assert!((90..=115).contains(&off), "off laptop at 40 %: {off}");
        let dim = alpha(&draw(GLink::Tb, 1, true, 2), 2.0, 13.0);
        assert!((105..=125).contains(&dim), "checking at 45 %: {dim}");
    }

    #[test]
    fn glyph_mapping_like_the_swift_selftest() {
        let s = Status::parse(
            br#"{"ts":"2026-12-02T14:32:00+08:00","jobs":[],"workers":[
            {"name":"a","switch":"off","reason":"unreachable"},{"name":"b","switch":"off","reason":"manual"},
            {"name":"c","switch":"on","path":"lan","iface":"Wi-Fi"},{"name":"d","switch":"on","path":"cable"}]}"#,
        )
        .unwrap();
        let w = &s.workers;
        assert_eq!(menu_bar_state(&w[2..3]), (GLink::Other, 1));
        assert_eq!(menu_bar_state(&w[0..1]), (GLink::Down, 1));
        assert_eq!(menu_bar_state(&w[1..2]), (GLink::Off, 1));
        assert_eq!(menu_bar_state(&w[2..4]), (GLink::Tb, 2));
        assert_eq!(menu_bar_state(w), (GLink::Down, 3));
        assert_eq!(
            menu_bar_state(&[w[1].clone(), w[1].clone()]),
            (GLink::Off, 2)
        );
        assert_eq!(menu_bar_state(&[]), (GLink::Tb, 1));
    }
}
