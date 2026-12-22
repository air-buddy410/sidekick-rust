//! Drawn parts (`Theme.swift`: drawDev, drawLink, the Switch style) and the flipped containers every
//! screen is laid out in (top-left origin, like SwiftUI).
use objc2::rc::Retained;
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
};
use objc2_app_kit::{
    NSBezierPath, NSButton, NSButtonType, NSCellImagePosition, NSColor, NSCompositingOperation,
    NSControl, NSEvent, NSLineCapStyle, NSResponder, NSTrackingArea, NSTrackingAreaOptions, NSView,
};
use objc2_foundation::{NSObject, NSPoint, NSRect, NSSize};
use sidekick_app::model::{Link, Up};
use sidekick_app::theme::{Tokens, tokens};
use sidekick_app::view::{Dev, Pt, Rect, link_curve, sub_cubic};
use std::cell::{Cell, RefCell};

/// `AccentColor` of Assets.xcassets: native selections and filled buttons carry white text on it
/// (white on the dark token accent would be 2.28:1, Theme.swift note).
pub fn accent_fill(dark: bool) -> u32 {
    if dark { 0x2F7772 } else { 0x2B6B66 }
}

pub enum Shape {
    Round {
        r: Rect,
        radius: f64,
        fill: Option<(u32, f64)>,
        stroke: Option<(u32, f64)>,
    },
    Oval {
        r: Rect,
        fill: (u32, f64),
    },
    Curve {
        p: [Pt; 4],
        color: u32,
        lw: f64,
        dash: Vec<f64>,
        round: bool,
    },
}

define_class!(
    /// A view that draws a list of shapes; decorative, so VoiceOver skips it.
    // SAFETY: NSView can be subclassed; isFlipped/drawRect: keep NSView's signatures.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickCanvas"]
    #[ivars = RefCell<Vec<Shape>>]
    pub struct Canvas;

    impl Canvas {
        // SAFETY: same signature as NSView's isFlipped.
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }

        // SAFETY: same signature as NSView's drawRect: (rect, no result).
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            for s in self.ivars().borrow().iter() {
                draw(s);
            }
        }
    }
);

impl Canvas {
    pub fn new(mtm: MainThreadMarker, w: f64, h: f64, shapes: Vec<Shape>) -> Retained<Canvas> {
        let this = Canvas::alloc(mtm).set_ivars(RefCell::new(shapes));
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w, h));
        // SAFETY: NSView's designated initializer on a freshly allocated instance.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

define_class!(
    /// Plain container with a top-left origin.
    // SAFETY: NSView can be subclassed; isFlipped keeps NSView's signature.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickFlip"]
    pub struct Flip;

    impl Flip {
        // SAFETY: same signature as NSView's isFlipped.
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }
    }
);

impl Flip {
    pub fn new(mtm: MainThreadMarker) -> Retained<Flip> {
        // SAFETY: NSView's `init` (zero frame) on a freshly allocated instance.
        unsafe { msg_send![Flip::alloc(mtm), init] }
    }
}

define_class!(
    /// Content view of the main window: a new size lays the page out again (widths flex).
    // SAFETY: NSView can be subclassed; isFlipped/setFrameSize: keep NSView's signatures.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickRoot"]
    pub struct Root;

    impl Root {
        // SAFETY: same signature as NSView's isFlipped.
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }

        // SAFETY: same signature as NSView's setFrameSize: (size, no result).
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: NSView's own setFrameSize:, same argument.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            crate::window::resized();
        }

        // SAFETY: same signature as NSResponder's mouseDown: (event, no result).
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            // the page runs under the transparent toolbar band, so a double-click there reaches
            // this view, not the titlebar: do what System Settings asks for a title bar
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            if e.clickCount() == 2
                && p.y < crate::window::BAR
                && let Some(w) = self.window()
            {
                let pref = objc2_foundation::NSUserDefaults::standardUserDefaults()
                    .stringForKey(&objc2_foundation::NSString::from_str("AppleActionOnDoubleClick"))
                    .map(|s| s.to_string());
                match pref.as_deref() {
                    Some("Minimize") => w.performMiniaturize(None),
                    Some("None") => {}
                    _ => w.performZoom(None),
                }
                return;
            }
            // SAFETY: NSView's own mouseDown:, same argument.
            let _: () = unsafe { msg_send![super(self), mouseDown: e] };
        }
    }
);

impl Root {
    pub fn new(mtm: MainThreadMarker) -> Retained<Root> {
        // SAFETY: NSView's `init` (zero frame) on a freshly allocated instance.
        unsafe { msg_send![Root::alloc(mtm), init] }
    }
}

define_class!(
    /// Round 38 pt toolbar button of 1.4.5 (macOS 26 toolbar): chip and 1 px ring, a darker chip
    /// on hover and press, the system focus ring around the circle; the image is the button's own.
    // SAFETY: NSButton can be subclassed; every override keeps its NSView/NSResponder signature.
    #[unsafe(super(NSButton, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickChip"]
    #[ivars = Cell<bool>]
    pub struct Chip;

    impl Chip {
        // SAFETY: same signature as NSView's drawRect: (rect, no result).
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let th = tokens(crate::ui::is_dark(self.mtm()));
            let fill = if self.isHighlighted() {
                th.chip_press
            } else if self.ivars().get() && self.isEnabled() {
                th.chip_hover
            } else {
                th.chip
            };
            let b = self.bounds();
            let r = NSRect::new(
                NSPoint::new(b.origin.x + 0.5, b.origin.y + 0.5),
                NSSize::new(b.size.width - 1.0, b.size.height - 1.0),
            );
            let p = NSBezierPath::bezierPathWithOvalInRect(r);
            ns_color(fill, 1.0).setFill();
            p.fill();
            ns_color(th.chip_ring, 1.0).setStroke();
            p.setLineWidth(1.0);
            p.stroke();
            // the glyph carries its colour (ui::symbol_tinted), centred on whole points
            if let Some(img) = self.image() {
                let s = img.size();
                let at = NSPoint::new(
                    ((b.size.width - s.width) / 2.0).round(),
                    ((b.size.height - s.height) / 2.0).round(),
                );
                let a = if self.isEnabled() { 1.0 } else { 0.35 };
                // SAFETY: a zero source rect draws the whole image; no hints.
                unsafe {
                    img.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                        NSRect::new(at, s),
                        NSRect::ZERO,
                        NSCompositingOperation::SourceOver,
                        a,
                        true,
                        None,
                    )
                };
            }
        }

        // SAFETY: same signature as NSResponder's mouseEntered: (event, no result).
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _e: &NSEvent) {
            self.ivars().set(true);
            NSView::setNeedsDisplay(self, true);
        }

        // SAFETY: same signature as NSResponder's mouseExited: (event, no result).
        #[unsafe(method(mouseExited:))]
        fn exited(&self, _e: &NSEvent) {
            self.ivars().set(false);
            NSView::setNeedsDisplay(self, true);
        }

        // SAFETY: same signature as NSView's drawFocusRingMask (no arguments, no result).
        #[unsafe(method(drawFocusRingMask))]
        fn focus_mask(&self) {
            NSBezierPath::bezierPathWithOvalInRect(self.bounds()).fill();
        }

        // SAFETY: same signature as NSView's focusRingMaskBounds (NSRect, no arguments).
        #[unsafe(method(focusRingMaskBounds))]
        fn focus_bounds(&self) -> NSRect {
            self.bounds()
        }

        // SAFETY: same signature as NSView's acceptsFirstMouse: (event, BOOL).
        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _e: Option<&NSEvent>) -> bool {
            true
        }

        // SAFETY: same signature as NSView's mouseDownCanMoveWindow (BOOL, no arguments).
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn can_move(&self) -> bool {
            false
        }
    }
);

impl Chip {
    pub fn new(mtm: MainThreadMarker) -> Retained<Chip> {
        let this = Chip::alloc(mtm).set_ivars(Cell::new(false));
        // SAFETY: NSView's designated initializer on a freshly allocated instance.
        let b: Retained<Chip> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        b.setButtonType(NSButtonType::MomentaryChange);
        b.setBordered(false);
        b.setImagePosition(NSCellImagePosition::ImageOnly);
        track(&b);
        b
    }
}

type Follow = Box<dyn Fn(bool)>;

/// How a `Hover` view draws: fill off/on (hover or focus) and an optional 1 px border.
pub struct HoverStyle {
    pub radius: f64,
    pub off: Option<u32>,
    pub on: u32,
    pub border: Option<u32>,
}

pub struct HoverIvars {
    style: HoverStyle,
    /// keyboard focus draws it on too (the S2 menu rows)
    forced: bool,
    hover: Cell<bool>,
    /// what else changes with it (the S2 row's title and shortcut colours), told the lit state
    follow: RefCell<Vec<Follow>>,
}

define_class!(
    /// Background that answers the pointer (S2 menu rows, Board cards that open something). Views
    /// are rebuilt with every render, so a new one starts hovered when the pointer is already on it.
    // SAFETY: NSView can be subclassed; every override keeps its NSView/NSResponder signature.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickHover"]
    #[ivars = HoverIvars]
    pub struct Hover;

    impl Hover {
        // SAFETY: same signature as NSView's drawRect: (rect, no result).
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let iv = self.ivars();
            let s = &iv.style;
            let fill = if iv.forced || iv.hover.get() {
                Some(s.on)
            } else {
                s.off
            };
            let b = self.bounds();
            let r = Rect::new(0.5, 0.5, b.size.width - 1.0, b.size.height - 1.0);
            draw(&round(
                r,
                s.radius,
                fill.map(|c| (c, 1.0)),
                s.border.map(|c| (c, 1.0)),
            ));
        }

        // SAFETY: same signature as NSView's viewDidMoveToWindow (no arguments, no result).
        #[unsafe(method(viewDidMoveToWindow))]
        fn moved(&self) {
            self.set_hover(mouse_inside(self));
        }

        // SAFETY: same signature as NSView's setFrameSize: (size, no result).
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: NSView's own setFrameSize:, same argument.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            // a card is framed after its content is laid out: the pointer may be on it already
            self.set_hover(mouse_inside(self));
        }

        // SAFETY: same signature as NSResponder's mouseEntered: (event, no result).
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _e: &NSEvent) {
            self.set_hover(true);
        }

        // SAFETY: same signature as NSResponder's mouseExited: (event, no result).
        #[unsafe(method(mouseExited:))]
        fn exited(&self, _e: &NSEvent) {
            self.set_hover(false);
        }
    }
);

impl Hover {
    pub fn new(mtm: MainThreadMarker, style: HoverStyle, forced: bool) -> Retained<Hover> {
        let this = Hover::alloc(mtm).set_ivars(HoverIvars {
            style,
            forced,
            hover: Cell::new(false),
            follow: RefCell::new(Vec::new()),
        });
        // SAFETY: NSView's designated initializer on a freshly allocated instance.
        let v: Retained<Hover> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        track(&v);
        v
    }

    pub fn lit(&self) -> bool {
        let iv = self.ivars();
        iv.forced || iv.hover.get()
    }

    /// `f` runs now and whenever the lit state changes.
    pub fn follow(&self, f: impl Fn(bool) + 'static) {
        f(self.lit());
        self.ivars().follow.borrow_mut().push(Box::new(f));
    }

    fn set_hover(&self, on: bool) {
        let iv = self.ivars();
        if iv.hover.replace(on) == on {
            return;
        }
        let lit = self.lit();
        for f in iv.follow.borrow().iter() {
            f(lit);
        }
        self.setNeedsDisplay(true);
    }
}

/// Enter/exit events for `v` over its visible part, active even while another app is in front
/// (the S2 panel never activates the app).
fn track(v: &NSView) {
    let opts = NSTrackingAreaOptions::MouseEnteredAndExited
        | NSTrackingAreaOptions::ActiveAlways
        | NSTrackingAreaOptions::InVisibleRect;
    // SAFETY: the owner is the view itself, which keeps the area; no user info.
    let a = unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(),
            NSRect::ZERO,
            opts,
            Some(v),
            None,
        )
    };
    v.addTrackingArea(&a);
}

fn mouse_inside(v: &NSView) -> bool {
    let Some(w) = v.window() else { return false };
    let p = v.convertPoint_fromView(w.mouseLocationOutsideOfEventStream(), None);
    let b = v.bounds();
    p.x >= b.origin.x
        && p.y >= b.origin.y
        && p.x < b.origin.x + b.size.width
        && p.y < b.origin.y + b.size.height
}

fn ns_color(hex: u32, a: f64) -> Retained<NSColor> {
    let c = |s: u32| ((hex >> s) & 255) as f64 / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(c(16), c(8), c(0), a)
}

fn rect(r: &Rect) -> NSRect {
    NSRect::new(NSPoint::new(r.x, r.y), NSSize::new(r.w, r.h))
}

fn pt(p: Pt) -> NSPoint {
    NSPoint::new(p.0, p.1)
}

fn draw(s: &Shape) {
    match s {
        Shape::Round {
            r,
            radius,
            fill,
            stroke,
        } => {
            let p =
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect(r), *radius, *radius);
            if let Some((c, a)) = fill {
                ns_color(*c, *a).setFill();
                p.fill();
            }
            if let Some((c, lw)) = stroke {
                ns_color(*c, 1.0).setStroke();
                p.setLineWidth(*lw);
                p.stroke();
            }
        }
        Shape::Oval { r, fill } => {
            ns_color(fill.0, fill.1).setFill();
            NSBezierPath::bezierPathWithOvalInRect(rect(r)).fill();
        }
        Shape::Curve {
            p,
            color,
            lw,
            dash,
            round,
        } => {
            let b = NSBezierPath::bezierPath();
            b.moveToPoint(pt(p[0]));
            b.curveToPoint_controlPoint1_controlPoint2(pt(p[3]), pt(p[1]), pt(p[2]));
            b.setLineWidth(*lw);
            b.setLineCapStyle(if *round {
                NSLineCapStyle::Round
            } else {
                NSLineCapStyle::Butt
            });
            if !dash.is_empty() {
                // SAFETY: the pattern points at `dash.len()` CGFloats that outlive the call.
                unsafe { b.setLineDash_count_phase(dash.as_ptr(), dash.len() as isize, 0.0) };
            }
            ns_color(*color, 1.0).setStroke();
            b.stroke();
        }
    }
}

fn round(r: Rect, radius: f64, fill: Option<(u32, f64)>, stroke: Option<(u32, f64)>) -> Shape {
    Shape::Round {
        r,
        radius,
        fill,
        stroke,
    }
}

/// `drawDev`: Mac mini, laptop or Mac Studio outline; `lit` = the accent light of a worker that works.
pub fn dev(out: &mut Vec<Shape>, d: Dev, r: Rect, th: &Tokens, lit: bool, dim: bool, lw: f64) {
    let ink = if dim { th.text2 } else { th.text };
    let face = Some((th.raised, 1.0));
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    match d {
        Dev::Mini => {
            let bh = w * 0.92 / 2.5;
            let b = Rect::new(x + w * 0.04, y + h * 0.86 - bh, w * 0.92, bh);
            out.push(round(b, h * 0.09, face, Some((ink, lw))));
            let dot = Rect::new(b.x + w * 0.1, b.mid_y() - lw * 1.1, lw * 2.2, lw * 2.2);
            out.push(Shape::Oval {
                r: dot,
                fill: (if lit { th.accent } else { th.text2 }, 1.0),
            });
        }
        Dev::Laptop => {
            let lid = Rect::new(x + w * 0.13, y + h * 0.04, w * 0.74, h * 0.68);
            out.push(round(lid, h * 0.06, face, Some((ink, lw))));
            if lit {
                let i = lw * 2.5;
                let screen = Rect::new(lid.x + i, lid.y + i, lid.w - 2.0 * i, lid.h - 2.0 * i);
                out.push(round(screen, h * 0.03, Some((th.accent, 0.30)), None));
            }
            let bh = (lw * 2.0).max(h * 0.1);
            out.push(round(
                Rect::new(x, lid.max_y(), w, bh),
                bh / 2.0,
                Some((ink, 1.0)),
                None,
            ));
        }
        Dev::Studio => {
            let b = Rect::new(x + w * 0.18, y + h * 0.3, w * 0.64, h * 0.56);
            out.push(round(b, h * 0.1, face, Some((ink, lw))));
            let d = lw * 1.8;
            for i in 0..2 {
                let r = Rect::new(
                    b.x + w * 0.07 + i as f64 * lw * 3.4,
                    b.max_y() - h * 0.2,
                    d,
                    d,
                );
                out.push(Shape::Oval {
                    r,
                    fill: (th.text2, 1.0),
                });
            }
            out.push(Shape::Oval {
                r: Rect::new(b.max_x() - w * 0.12, b.max_y() - h * 0.2, d, d),
                fill: (if lit { th.accent } else { th.text2 }, 1.0),
            });
        }
    }
}

/// `drawLink` (DBD §3): style = path, colour = state, a gap = not connected; a plug at each end.
#[allow(clippy::too_many_arguments)]
pub fn link(
    out: &mut Vec<Shape>,
    a: Pt,
    b: Pt,
    l: Link,
    up: Up,
    th: &Tokens,
    lw: f64,
    locked: bool,
) {
    let color = match up {
        Up::Up => th.accent,
        _ if locked => th.warn,
        Up::Down => th.fail,
        Up::Off => th.text2,
    };
    let (dash, round_cap) = dash(l, lw);
    let c = link_curve(a, b);
    let pieces = if up == Up::Up {
        vec![c]
    } else {
        vec![sub_cubic(c, 0.0, 0.42), sub_cubic(c, 0.58, 1.0)]
    };
    for p in pieces {
        out.push(Shape::Curve {
            p,
            color,
            lw,
            dash: dash.clone(),
            round: round_cap,
        });
    }
    let (pw, ph) = (lw * 2.2, lw * 3.4);
    for (p, dir) in [(a, 1.0), (b, -1.0)] {
        let r = Rect::new(p.0 + dir * pw * 0.3 - pw / 2.0, p.1 - ph / 2.0, pw, ph);
        out.push(round(r, lw * 0.6, Some((color, 1.0)), None));
    }
}

/// Dash pattern of a cable by path (DBD §3); true = round caps (the dotted Wi-Fi line).
pub fn dash(l: Link, lw: f64) -> (Vec<f64>, bool) {
    match l {
        Link::Cable => (vec![], false),
        Link::Lan => (vec![lw * 3.2, lw * 1.6], false),
        Link::Wifi => (vec![0.01, lw * 2.1], true),
        Link::Vpn => (vec![lw * 4.5, lw * 1.6, lw * 0.9, lw * 1.6], false),
    }
}

/// Switch with a visible off track (DBD §4): off = text2 at 75 % light / 70 % dark, on = AccentColor.
pub fn switch(on: bool, big: bool, dark: bool, th: &Tokens) -> (Vec<Shape>, f64, f64) {
    let (w, h) = if big { (38.0, 22.0) } else { (26.0, 15.0) };
    let track = if on {
        (accent_fill(dark), 1.0)
    } else {
        (th.text2, if dark { 0.70 } else { 0.75 })
    };
    let d = h - 3.0;
    let kx = if on { w - 1.5 - d } else { 1.5 };
    let shapes = vec![
        round(Rect::new(0.0, 0.0, w, h), h / 2.0, Some(track), None),
        Shape::Oval {
            r: Rect::new(kx, 2.0, d, d),
            fill: (0x000000, 0.25),
        },
        Shape::Oval {
            r: Rect::new(kx, 1.5, d, d),
            fill: (0xFFFFFF, 1.0),
        },
    ];
    (shapes, w, h)
}
