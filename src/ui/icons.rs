use eframe::egui::{
    epaint::CubicBezierShape, Color32, Painter, Pos2, Rect, Rounding, Shape, Stroke, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Dashboard,
    Library,
    Profiles,
    Clock,
    Settings,
    About,
    Plus,
    Import,
    Export,
    Trash,
    Switch,
    Play,
    Check,
    Close,
    Edit,
    Refresh,
    Folder,
    Warning,
    Save,
    Shield,
    ChevronDown,
    ChevronRight,
    Link,
}

struct Pen<'a> {
    painter: &'a Painter,
    origin: Pos2,
    s: f32,
    color: Color32,
    stroke: Stroke,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x - 12.0, y - 12.0) * self.s
    }

    fn line(&self, pts: &[(f32, f32)]) {
        let points: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter.add(Shape::line(points, self.stroke));
    }

    fn closed(&self, pts: &[(f32, f32)]) {
        let points: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter.add(Shape::closed_line(points, self.stroke));
    }

    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) {
        self.painter.rect_stroke(
            Rect::from_two_pos(self.p(x0, y0), self.p(x1, y1)),
            Rounding::same(r * self.s),
            self.stroke,
        );
    }

    fn circle(&self, x: f32, y: f32, r: f32) {
        self.painter
            .circle_stroke(self.p(x, y), r * self.s, self.stroke);
    }

    fn dot(&self, x: f32, y: f32, r: f32) {
        self.painter
            .circle_filled(self.p(x, y), r * self.s, self.color);
    }

    fn bezier(&self, pts: [(f32, f32); 4]) {
        let points = pts.map(|(x, y)| self.p(x, y));
        self.painter
            .add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
                points,
                false,
                Color32::TRANSPARENT,
                self.stroke,
            )));
    }

    fn arc(&self, cx: f32, cy: f32, r: f32, from_deg: f32, to_deg: f32) {
        let steps = 28;
        let pts: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let a = (from_deg + (to_deg - from_deg) * i as f32 / steps as f32).to_radians();
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.line(&pts);
    }
}

impl Icon {
    pub fn paint(self, painter: &Painter, center: Pos2, size: f32, color: Color32) {
        let s = size / 24.0;
        let pen = Pen {
            painter,
            origin: center,
            s,
            color,
            stroke: Stroke::new((1.7 * s).max(1.1), color),
        };
        match self {
            Icon::Dashboard => {
                pen.rect(3.5, 3.5, 10.0, 10.0, 2.0);
                pen.rect(14.0, 3.5, 20.5, 10.0, 2.0);
                pen.rect(3.5, 14.0, 10.0, 20.5, 2.0);
                pen.rect(14.0, 14.0, 20.5, 20.5, 2.0);
            }
            Icon::Library => {
                pen.rect(2.5, 6.5, 21.5, 18.0, 5.0);
                pen.line(&[(6.5, 12.2), (10.5, 12.2)]);
                pen.line(&[(8.5, 10.2), (8.5, 14.2)]);
                pen.dot(15.2, 11.2, 1.2);
                pen.dot(17.8, 13.8, 1.2);
            }
            Icon::Profiles => {
                pen.circle(12.0, 8.0, 4.0);
                pen.bezier([(4.0, 21.0), (4.0, 13.5), (20.0, 13.5), (20.0, 21.0)]);
            }
            Icon::Clock => {
                pen.circle(12.0, 12.0, 9.0);
                pen.line(&[(12.0, 6.5), (12.0, 12.0), (15.8, 14.2)]);
            }
            Icon::Settings => {
                for (x, y) in [(8.0, 6.0), (16.0, 12.0), (10.0, 18.0)] {
                    pen.line(&[(3.0, y), (x - 3.2, y)]);
                    pen.line(&[(x + 3.2, y), (21.0, y)]);
                    pen.circle(x, y, 2.5);
                }
            }
            Icon::About => {
                pen.circle(12.0, 12.0, 9.0);
                pen.dot(12.0, 7.8, 1.15);
                pen.line(&[(12.0, 11.2), (12.0, 17.0)]);
            }
            Icon::Plus => {
                pen.line(&[(12.0, 5.0), (12.0, 19.0)]);
                pen.line(&[(5.0, 12.0), (19.0, 12.0)]);
            }
            Icon::Import => {
                pen.line(&[(12.0, 3.5), (12.0, 15.0)]);
                pen.line(&[(7.5, 10.5), (12.0, 15.0), (16.5, 10.5)]);
                pen.line(&[(4.0, 15.0), (4.0, 20.0), (20.0, 20.0), (20.0, 15.0)]);
            }
            Icon::Export => {
                pen.line(&[(12.0, 15.0), (12.0, 3.5)]);
                pen.line(&[(7.5, 8.0), (12.0, 3.5), (16.5, 8.0)]);
                pen.line(&[(4.0, 15.0), (4.0, 20.0), (20.0, 20.0), (20.0, 15.0)]);
            }
            Icon::Trash => {
                pen.line(&[(4.0, 7.0), (20.0, 7.0)]);
                pen.line(&[(9.0, 7.0), (9.0, 4.0), (15.0, 4.0), (15.0, 7.0)]);
                pen.line(&[(6.0, 7.0), (7.0, 20.0), (17.0, 20.0), (18.0, 7.0)]);
                pen.line(&[(10.0, 11.0), (10.0, 16.0)]);
                pen.line(&[(14.0, 11.0), (14.0, 16.0)]);
            }
            Icon::Switch => {
                pen.line(&[(4.0, 8.0), (19.5, 8.0)]);
                pen.line(&[(15.5, 4.0), (19.5, 8.0), (15.5, 12.0)]);
                pen.line(&[(20.0, 16.0), (4.5, 16.0)]);
                pen.line(&[(8.5, 12.0), (4.5, 16.0), (8.5, 20.0)]);
            }
            Icon::Play => {
                painter.add(Shape::convex_polygon(
                    vec![pen.p(7.0, 4.5), pen.p(19.5, 12.0), pen.p(7.0, 19.5)],
                    color,
                    Stroke::new(2.0 * s, color),
                ));
            }
            Icon::Check => pen.line(&[(5.0, 12.5), (10.0, 17.5), (19.0, 7.0)]),
            Icon::Close => {
                pen.line(&[(6.0, 6.0), (18.0, 18.0)]);
                pen.line(&[(18.0, 6.0), (6.0, 18.0)]);
            }
            Icon::Edit => {
                pen.closed(&[
                    (4.0, 20.0),
                    (5.0, 15.0),
                    (16.0, 4.0),
                    (20.0, 8.0),
                    (9.0, 19.0),
                ]);
                pen.line(&[(13.0, 7.0), (17.0, 11.0)]);
            }
            Icon::Refresh => {
                pen.arc(12.0, 12.0, 8.0, -40.0, 230.0);
                pen.line(&[(19.5, 3.5), (19.5, 8.5), (14.5, 8.5)]);
            }
            Icon::Folder => pen.closed(&[
                (3.0, 6.0),
                (9.0, 6.0),
                (11.5, 9.0),
                (21.0, 9.0),
                (21.0, 19.0),
                (3.0, 19.0),
            ]),
            Icon::Warning => {
                pen.closed(&[(12.0, 3.5), (22.0, 20.0), (2.0, 20.0)]);
                pen.line(&[(12.0, 9.5), (12.0, 14.0)]);
                pen.dot(12.0, 17.0, 1.1);
            }
            Icon::Save => {
                pen.rect(4.0, 4.0, 20.0, 20.0, 2.5);
                pen.line(&[(8.0, 4.0), (8.0, 9.0), (16.0, 9.0), (16.0, 4.0)]);
                pen.line(&[(8.0, 20.0), (8.0, 14.0), (16.0, 14.0), (16.0, 20.0)]);
            }
            Icon::Shield => {
                pen.closed(&[
                    (12.0, 3.0),
                    (20.0, 6.0),
                    (20.0, 12.0),
                    (12.0, 21.0),
                    (4.0, 12.0),
                    (4.0, 6.0),
                ]);
                pen.line(&[(8.5, 12.0), (11.0, 14.5), (15.5, 9.5)]);
            }
            Icon::ChevronDown => pen.line(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]),
            Icon::ChevronRight => pen.line(&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)]),
            Icon::Link => {
                pen.rect(3.0, 8.5, 12.0, 15.5, 3.5);
                pen.rect(12.0, 8.5, 21.0, 15.5, 3.5);
                pen.line(&[(9.0, 12.0), (15.0, 12.0)]);
            }
        }
    }
}
