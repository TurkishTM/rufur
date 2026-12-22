use swf::{FillStyle, Tag};

fn main() {
    let mut args = std::env::args().skip(1);
    let input = args.next().expect("usage: unrotate_fills <in.swf> <out.swf>");
    let output = args.next().expect("usage: unrotate_fills <in.swf> <out.swf>");
    let data = std::fs::read(&input).expect("read");
    let buf = swf::decompress_swf(&data[..]).expect("decompress");
    let swf_file = swf::parse_swf(&buf).expect("parse");
    let header = swf_file.header.clone();
    let mut tags = swf_file.tags.clone();

    let mut changed = 0;
    for tag in &mut tags {
        if let Tag::DefineShape(shape) = tag {
            for fill in &mut shape.styles.fill_styles {
                if let FillStyle::LinearGradient(g) = fill {
                    let m = g.matrix;
                    if m.a.to_f64() == 0.0 && m.d.to_f64() == 0.0 {
                        // rotated: x' = c*y + tx, y' = b*x + ty  ->  put the axis back on x
                        let b = m.b;
                        let c = m.c;
                        g.matrix.a = c;
                        g.matrix.b = swf::Fixed16::from_f64(0.0);
                        g.matrix.c = swf::Fixed16::from_f64(0.0);
                        g.matrix.d = b;
                        changed += 1;
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    swf::write::write_swf(&header, &tags, &mut out).expect("write");
    std::fs::write(&output, &out).expect("write file");
    println!("unrotated {changed} linear fills -> {output}");
}
