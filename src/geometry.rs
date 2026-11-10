use crate::config::{Config, Rgba};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Fill {
        polygons: Vec<Vec<Point>>,
        color: Rgba,
    },
    Ring {
        center: Point,
        radius: f32,
        width: f32,
        color: Rgba,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub shapes: Vec<Shape>,
    pub extent: f32,
}

impl Scene {
    fn push_fill(&mut self, polygons: Vec<Vec<Point>>, color: Rgba) {
        if polygons.is_empty() {
            return;
        }
        for polygon in &polygons {
            for p in polygon {
                self.extend(*p);
            }
        }
        self.shapes.push(Shape::Fill { polygons, color });
    }

    fn push_ring(&mut self, radius: f32, width: f32, color: Rgba) {
        self.extent = self.extent.max(radius + width * 0.5 + 1.0);
        self.shapes.push(Shape::Ring {
            center: Point::new(0.0, 0.0),
            radius,
            width,
            color,
        });
    }

    fn extend(&mut self, p: Point) {
        self.extent = self.extent.max(p.x.abs()).max(p.y.abs());
    }
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Point> {
    vec![
        Point::new(x0, y0),
        Point::new(x1, y0),
        Point::new(x1, y1),
        Point::new(x0, y1),
    ]
}

fn expand_rect(x0: f32, y0: f32, x1: f32, y1: f32, by: f32) -> Vec<Point> {
    rect(x0 - by, y0 - by, x1 + by, y1 + by)
}

fn half_outline_rect(x0: f32, y0: f32, x1: f32, y1: f32, by: f32) -> Vec<Vec<Point>> {
    vec![rect(x0 - by, y0 - by, x1, y0), rect(x0 - by, y0, x0, y1)]
}

fn half_outline_diagonal(
    dir: Point,
    perp: Point,
    near: f32,
    far: f32,
    half_width: f32,
    outline_width: f32,
) -> Vec<Vec<Point>> {
    let edges = [
        (
            near - outline_width,
            -half_width - outline_width,
            far,
            -half_width,
        ),
        (near - outline_width, -half_width, near, half_width),
    ];
    edges
        .into_iter()
        .map(|(start, side_start, end, side_end)| {
            let corner = |along: f32, side: f32| {
                Point::new(dir.x * along + perp.x * side, dir.y * along + perp.y * side)
            };
            vec![
                corner(start, side_start),
                corner(end, side_end),
                corner(end, side_end + outline_width),
                corner(start, side_start + outline_width),
            ]
        })
        .collect()
}

fn diagonal_rect(dir: Point, perp: Point, near: f32, far: f32, half_width: f32) -> Vec<Point> {
    let corner = |along: f32, side: f32| {
        Point::new(dir.x * along + perp.x * side, dir.y * along + perp.y * side)
    };
    vec![
        corner(near, -half_width),
        corner(far, -half_width),
        corner(far, half_width),
        corner(near, half_width),
    ]
}

fn poly_bounds(poly: &[Point]) -> (f32, f32, f32, f32) {
    poly.iter().fold(
        (
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ),
        |(min_x, max_x, min_y, max_y), p| {
            (
                min_x.min(p.x),
                max_x.max(p.x),
                min_y.min(p.y),
                max_y.max(p.y),
            )
        },
    )
}

fn expand_poly_rect(poly: &[Point], by: f32) -> Vec<Point> {
    let (min_x, max_x, min_y, max_y) = poly_bounds(poly);
    expand_rect(min_x, min_y, max_x, max_y, by)
}

pub fn scale_factor(cfg: &Config, screen_height: f32, zoom: f32) -> f32 {
    if !screen_height.is_finite() || screen_height <= 0.0 {
        return 1.0;
    }
    let reference = cfg.screen_height.max(1) as f32;
    let base = if cfg.scale_with_screen {
        screen_height / reference
    } else {
        1.0
    };
    let zoom = if zoom.is_finite() && zoom > 0.0 {
        zoom
    } else {
        1.0
    };
    (base * zoom).clamp(0.02, 128.0)
}

pub fn build_scene(cfg: &Config, screen_height: f32, zoom: f32) -> Scene {
    let scale = scale_factor(cfg, screen_height, zoom);
    let mut scene = Scene::default();

    let outline_width = if cfg.outline == 0 {
        0.0
    } else {
        (scale.max(1.0)).round()
    };
    let thickness = ((cfg.thickness as f32 * scale).round()).max(1.0);
    let gap = ((cfg.gap.max(0) as f32) * scale).round();
    let length = ((cfg.length as f32) * scale).round().max(0.0);
    let half = thickness * 0.5;

    let dot_enabled = cfg.center_dot || cfg.style == 6;
    let show_arms = cfg.style != 6 && length > 0.0;

    match cfg.style {
        1 | 3 => {
            if show_arms {
                let radius = (gap + length).max(0.5);
                match cfg.outline {
                    0 => {}
                    1 => {
                        scene.push_ring(radius, thickness + outline_width * 2.0, cfg.outline_color)
                    }
                    _ => scene.push_ring(
                        radius + thickness * 0.5 + outline_width * 0.5,
                        outline_width,
                        cfg.outline_color,
                    ),
                }
                scene.push_ring(radius, thickness, cfg.color);
            }
        }
        7 | 9 => {
            if show_arms {
                let k = std::f32::consts::FRAC_1_SQRT_2;
                let directions = [
                    (Point::new(k, k), Point::new(-k, k)),
                    (Point::new(k, -k), Point::new(k, k)),
                    (Point::new(-k, -k), Point::new(k, -k)),
                    (Point::new(-k, k), Point::new(-k, -k)),
                ];
                let near = gap;
                let far = near + length;
                let mut fills = Vec::with_capacity(4);
                let mut outlines = Vec::with_capacity(4);
                for (dir, perp) in directions {
                    fills.push(diagonal_rect(dir, perp, near, far, half));
                    if outline_width > 0.0 {
                        if cfg.outline == 2 {
                            outlines.extend(half_outline_diagonal(
                                dir,
                                perp,
                                near,
                                far,
                                half,
                                outline_width,
                            ));
                        } else {
                            outlines.push(diagonal_rect(
                                dir,
                                perp,
                                near - outline_width,
                                far + outline_width,
                                half + outline_width,
                            ));
                        }
                    }
                }
                scene.push_fill(outlines, cfg.outline_color);
                scene.push_fill(fills, cfg.color);
            }
        }
        8 => {
            if show_arms {
                let outer = (gap + length).max(0.5);
                let t = thickness.min(outer * 2.0);
                let inner = (outer - t).max(0.0);
                let panels = vec![
                    rect(-outer, -outer, outer, -inner),
                    rect(-outer, inner, outer, outer),
                    rect(-outer, -inner, -inner, inner),
                    rect(inner, -inner, outer, inner),
                ];
                if outline_width > 0.0 {
                    let outlines: Vec<Vec<Point>> = if cfg.outline == 2 {
                        vec![
                            rect(
                                -outer - outline_width,
                                -outer - outline_width,
                                outer + outline_width,
                                -outer,
                            ),
                            rect(
                                -outer - outline_width,
                                outer,
                                outer + outline_width,
                                outer + outline_width,
                            ),
                            rect(-outer - outline_width, -outer, -outer, outer),
                            rect(outer, -outer, outer + outline_width, outer),
                        ]
                    } else {
                        panels
                            .iter()
                            .map(|poly| expand_poly_rect(poly, outline_width))
                            .collect()
                    };
                    scene.push_fill(outlines, cfg.outline_color);
                }
                scene.push_fill(panels, cfg.color);
            }
        }
        _ => {
            if show_arms {
                let near = gap;
                let far = gap + length;
                if far > near {
                    let mut fills = Vec::with_capacity(4);
                    let mut outlines = Vec::with_capacity(4);

                    let mut arm = |vertical: bool, negative: bool| {
                        let (x0, y0, x1, y1) = match (vertical, negative) {
                            (false, false) => (near, -half, far, half),
                            (false, true) => (-far, -half, -near, half),
                            (true, false) => (-half, near, half, far),
                            (true, true) => (-half, -far, half, -near),
                        };
                        fills.push(rect(x0, y0, x1, y1));
                        if outline_width > 0.0 {
                            if cfg.outline == 2 {
                                outlines.extend(half_outline_rect(x0, y0, x1, y1, outline_width));
                            } else {
                                outlines.push(expand_rect(x0, y0, x1, y1, outline_width));
                            }
                        }
                    };

                    arm(false, false);
                    arm(false, true);
                    arm(true, false);
                    if !cfg.t_style {
                        arm(true, true);
                    }

                    scene.push_fill(outlines, cfg.outline_color);
                    scene.push_fill(fills, cfg.color);
                }
            }
        }
    }

    if dot_enabled {
        let d = thickness.max(1.0);
        let half_dot = d * 0.5;
        if outline_width > 0.0 {
            let outline = if cfg.outline == 2 {
                half_outline_rect(-half_dot, -half_dot, half_dot, half_dot, outline_width)
            } else {
                vec![expand_rect(
                    -half_dot,
                    -half_dot,
                    half_dot,
                    half_dot,
                    outline_width,
                )]
            };
            scene.push_fill(outline, cfg.outline_color);
        }
        scene.push_fill(
            vec![rect(-half_dot, -half_dot, half_dot, half_dot)],
            cfg.color,
        );
    }

    if scene.extent.is_finite() {
        scene.extent = scene.extent.max(1.0);
    } else {
        scene.extent = 1.0;
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill_count(scene: &Scene) -> usize {
        scene
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Fill { .. }))
            .count()
    }

    #[test]
    fn cross_has_four_arms_and_outline() {
        let cfg = Config::default();
        let scene = build_scene(&cfg, 1080.0, 1.0);
        assert_eq!(fill_count(&scene), 2);
        let Shape::Fill { polygons, .. } = &scene.shapes[1] else {
            panic!("expected fill");
        };
        assert_eq!(polygons.len(), 4);
        assert!(scene.extent >= 5.0);
    }

    #[test]
    fn t_style_removes_top_arm() {
        let cfg = Config {
            t_style: true,
            ..Config::default()
        };
        let scene = build_scene(&cfg, 1080.0, 1.0);
        let Shape::Fill { polygons, .. } = &scene.shapes[1] else {
            panic!("expected fill");
        };
        assert_eq!(polygons.len(), 3);
    }

    #[test]
    fn dot_only_has_no_arms() {
        let cfg = Config {
            style: 6,
            ..Config::default()
        };
        let scene = build_scene(&cfg, 1080.0, 1.0);
        assert_eq!(fill_count(&scene), 2);
        let Shape::Fill { polygons, .. } = &scene.shapes[1] else {
            panic!("expected fill");
        };
        assert_eq!(polygons.len(), 1);
    }

    #[test]
    fn circle_uses_ring() {
        let cfg = Config {
            style: 3,
            ..Config::default()
        };
        let scene = build_scene(&cfg, 1080.0, 1.0);
        assert!(scene.shapes.iter().any(|s| matches!(s, Shape::Ring { .. })));
    }

    #[test]
    fn scaling_doubles_geometry() {
        let cfg = Config::default();
        let a = build_scene(&cfg, 1080.0, 1.0);
        let b = build_scene(&cfg, 2160.0, 1.0);
        assert!(b.extent > a.extent * 1.9);
        let c = build_scene(&cfg, 1080.0, 2.0);
        assert!((c.extent - b.extent).abs() < 0.001);
    }

    #[test]
    fn zero_length_still_shows_dot() {
        let cfg = Config {
            length: 0,
            center_dot: true,
            ..Config::default()
        };
        let scene = build_scene(&cfg, 1080.0, 1.0);
        assert_eq!(fill_count(&scene), 2);
        assert!(!scene.shapes.is_empty());
    }

    #[test]
    fn invalid_zoom_is_safe() {
        let cfg = Config::default();
        let scene = build_scene(&cfg, 1080.0, f32::NAN);
        assert!(scene.extent.is_finite());
    }

    #[test]
    fn length_keeps_inner_end_fixed() {
        let short = Config {
            style: 4,
            outline: 0,
            gap: 3,
            length: 5,
            center_dot: false,
            ..Config::default()
        };
        let long = Config {
            length: 10,
            ..short.clone()
        };
        let short_scene = build_scene(&short, 1080.0, 1.0);
        let long_scene = build_scene(&long, 1080.0, 1.0);
        let Shape::Fill {
            polygons: short_polys,
            ..
        } = &short_scene.shapes[0]
        else {
            panic!("expected fill");
        };
        let Shape::Fill {
            polygons: long_polys,
            ..
        } = &long_scene.shapes[0]
        else {
            panic!("expected fill");
        };

        assert_eq!(short_polys[0][0].x, 3.0);
        assert_eq!(long_polys[0][0].x, 3.0);
        assert_eq!(short_polys[0][1].x, 8.0);
        assert_eq!(long_polys[0][1].x, 13.0);
    }

    #[test]
    fn diagonal_length_keeps_inner_end_fixed() {
        let short = Config {
            style: 7,
            outline: 0,
            gap: 3,
            length: 5,
            center_dot: false,
            ..Config::default()
        };
        let long = Config {
            length: 10,
            ..short.clone()
        };
        let short_scene = build_scene(&short, 1080.0, 1.0);
        let long_scene = build_scene(&long, 1080.0, 1.0);
        let Shape::Fill {
            polygons: short_polys,
            ..
        } = &short_scene.shapes[0]
        else {
            panic!("expected fill");
        };
        let Shape::Fill {
            polygons: long_polys,
            ..
        } = &long_scene.shapes[0]
        else {
            panic!("expected fill");
        };

        assert_eq!(short_polys[0][0], long_polys[0][0]);
        assert_ne!(short_polys[0][1], long_polys[0][1]);
    }

    #[test]
    fn zero_length_removes_all_arm_styles() {
        for style in [0, 1, 2, 3, 4, 5, 7, 8, 9] {
            let cfg = Config {
                style,
                length: 0,
                center_dot: false,
                ..Config::default()
            };
            let scene = build_scene(&cfg, 1080.0, 1.0);
            assert!(scene.shapes.is_empty(), "style {style}");
        }
    }

    #[test]
    fn negative_gap_is_treated_as_zero() {
        let at_zero = Config {
            style: 4,
            outline: 0,
            gap: 0,
            length: 6,
            center_dot: false,
            ..Config::default()
        };
        let negative = Config {
            gap: -50,
            ..at_zero.clone()
        };
        let zero_scene = build_scene(&at_zero, 1080.0, 1.0);
        let negative_scene = build_scene(&negative, 1080.0, 1.0);
        assert_eq!(zero_scene, negative_scene);

        let Shape::Fill { polygons, .. } = &negative_scene.shapes[0] else {
            panic!("expected fill");
        };
        assert_eq!(polygons[0][0].x, 0.0);
        assert_eq!(polygons[0][1].x, 6.0);
        assert!(polygons
            .iter()
            .flatten()
            .all(|p| p.x.is_finite() && p.y.is_finite()));
    }

    #[test]
    fn half_outline_covers_top_and_left_edges_along_the_whole_arm() {
        let full = Config {
            style: 4,
            outline: 1,
            gap: 3,
            length: 8,
            center_dot: false,
            ..Config::default()
        };
        let half = Config {
            outline: 2,
            ..full.clone()
        };
        let full_scene = build_scene(&full, 1080.0, 1.0);
        let half_scene = build_scene(&half, 1080.0, 1.0);
        let Shape::Fill {
            polygons: full_outline,
            ..
        } = &full_scene.shapes[0]
        else {
            panic!("expected outline fill");
        };
        let Shape::Fill {
            polygons: half_outline,
            ..
        } = &half_scene.shapes[0]
        else {
            panic!("expected outline fill");
        };

        assert_eq!(full_outline.len(), 4);
        assert_eq!(half_outline.len(), 8);
        assert_eq!(full_outline[0][0].x, 2.0);
        assert_eq!(half_outline[0][0], Point::new(2.0, -1.5));
        assert_eq!(half_outline[0][1], Point::new(11.0, -1.5));
        assert_eq!(half_outline[0][2], Point::new(11.0, -0.5));
        assert_eq!(half_outline[1][0], Point::new(2.0, -0.5));
        assert_eq!(half_outline[1][3], Point::new(2.0, 0.5));

        let bottom_arm_top_edge = &half_outline[4];
        assert_eq!(bottom_arm_top_edge[0].y, 2.0);
        assert_eq!(bottom_arm_top_edge[1].y, 2.0);
        assert_eq!(bottom_arm_top_edge[1].x, 0.5);
        let top_arm_top_edge = &half_outline[6];
        assert_eq!(top_arm_top_edge[0].y, -12.0);
        assert_eq!(top_arm_top_edge[1].y, -12.0);
        assert_eq!(top_arm_top_edge[1].x, 0.5);
    }

    #[test]
    fn half_outline_dot_has_full_top_and_left_edges() {
        let cfg = Config {
            style: 6,
            outline: 2,
            thickness: 4,
            ..Config::default()
        };
        let scene = build_scene(&cfg, 1080.0, 1.0);
        let Shape::Fill { polygons, .. } = &scene.shapes[0] else {
            panic!("expected outline fill");
        };
        assert_eq!(polygons.len(), 2);
        assert_eq!(polygons[0][0], Point::new(-3.0, -3.0));
        assert_eq!(polygons[1][3], Point::new(-3.0, 2.0));
    }

    #[test]
    fn half_outline_diagonal_is_not_shortened() {
        let cfg = Config {
            style: 7,
            outline: 2,
            gap: 3,
            length: 8,
            ..Config::default()
        };
        let scene = build_scene(&cfg, 1080.0, 1.0);
        let Shape::Fill { polygons, .. } = &scene.shapes[0] else {
            panic!("expected outline fill");
        };
        assert_eq!(polygons.len(), 8);
        assert!(polygons[0].iter().any(|point| point.x > 7.0));
        assert!(polygons[0].iter().any(|point| point.x < 2.0));
    }

    #[test]
    fn outline_modes_are_visually_distinct() {
        for style in 0..=9 {
            let full = Config {
                style,
                outline: 1,
                gap: 3,
                length: 8,
                ..Config::default()
            };
            let half = Config {
                outline: 2,
                ..full.clone()
            };
            let full_scene = build_scene(&full, 1080.0, 1.0);
            let half_scene = build_scene(&half, 1080.0, 1.0);
            assert_ne!(full_scene.shapes, half_scene.shapes, "style {style}");
        }
    }

    #[test]
    fn gap_grows_smoothly_from_zero() {
        let base = Config {
            style: 4,
            outline: 0,
            gap: 0,
            length: 6,
            center_dot: false,
            ..Config::default()
        };
        let mut previous = 0.0;
        for gap in 0..=8 {
            let cfg = Config {
                gap,
                ..base.clone()
            };
            let scene = build_scene(&cfg, 1080.0, 1.0);
            let Shape::Fill { polygons, .. } = &scene.shapes[0] else {
                panic!("expected fill");
            };
            let inner = polygons[0][0].x;
            assert_eq!(inner, gap as f32);
            assert!(inner >= previous);
            previous = inner;
        }
    }
}
