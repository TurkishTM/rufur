use swf::*;

fn rect(w: i32, h: i32) -> Rectangle<Twips> {
    Rectangle { x_min: Twips::ZERO, x_max: Twips::new(w), y_min: Twips::ZERO, y_max: Twips::new(h) }
}

fn main() {
    let rotated = std::env::args().nth(1).map(|a| a == "rotated").unwrap_or(false);
    let out_path = std::env::args().nth(2).unwrap_or_else(|| "/tmp/gen.swf".into());
    let w = 200 * 20;
    let h = 100 * 20;
    let matrix = if rotated {
        Matrix { a: Fixed16::from_f32(0.0), b: Fixed16::from_f32(h as f32 / 32768.0),
                 c: Fixed16::from_f32(-(w as f32) / 32768.0), d: Fixed16::from_f32(0.0),
                 tx: Twips::new(w), ty: Twips::ZERO }
    } else {
        Matrix { a: Fixed16::from_f32(w as f32 / 32768.0), b: Fixed16::from_f32(0.0),
                 c: Fixed16::from_f32(0.0), d: Fixed16::from_f32(h as f32 / 32768.0),
                 tx: Twips::ZERO, ty: Twips::ZERO }
    };
    let gradient = Gradient {
        matrix,
        records: vec![
            GradientRecord { ratio: 0, color: Color::from_rgb(0xFF0000, 255) },
            GradientRecord { ratio: 255, color: Color::from_rgb(0x0000FF, 255) },
        ],
        spread: GradientSpread::Pad,
        interpolation: GradientInterpolation::Rgb,
    };
    let shape = Shape {
        version: 3, id: 1, shape_bounds: rect(w, h), edge_bounds: rect(w, h), flags: ShapeFlag::empty(),
        styles: ShapeStyles { fill_styles: vec![FillStyle::LinearGradient(gradient)], line_styles: vec![] },
        shape: vec![
            ShapeRecord::StyleChange(Box::new(StyleChangeData { move_to: Some(Point::new(Twips::ZERO, Twips::ZERO)),
                fill_style_0: Some(1), fill_style_1: None, line_style: None, new_styles: None })),
            ShapeRecord::StraightEdge { delta: PointDelta::new(Twips::new(w), Twips::ZERO) },
            ShapeRecord::StraightEdge { delta: PointDelta::new(Twips::ZERO, Twips::new(h)) },
            ShapeRecord::StraightEdge { delta: PointDelta::new(Twips::new(-w), Twips::ZERO) },
            ShapeRecord::StraightEdge { delta: PointDelta::new(Twips::ZERO, Twips::new(-h)) },
        ],
    };
    let tags = vec![
        Tag::SetBackgroundColor(Color::from_rgb(0x000000, 255)),
        Tag::DefineShape(Box::new(shape)),
        Tag::PlaceObject(Box::new(PlaceObject { version: 2, action: PlaceObjectAction::Place(1u16), depth: 1u16,
            matrix: None, color_transform: None, ratio: None, name: None, clip_depth: None,
            class_name: None, filters: None, background_color: None, blend_mode: None,
            clip_actions: None, has_image: false, is_bitmap_cached: None, is_visible: None, amf_data: None })),
        Tag::ShowFrame,
        Tag::End,
    ];
    let header = Header { compression: Compression::None, version: 6, stage_size: rect(w, h),
        frame_rate: Fixed8::from_f32(24.0), num_frames: 1 };
    let mut out = Vec::new();
    swf::write::write_swf(&header, &tags, &mut out).expect("write");
    std::fs::write(&out_path, &out).expect("write file");
    println!("wrote {out_path} (rotated={rotated})");
}
