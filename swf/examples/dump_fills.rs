use swf::{FillStyle, Tag};

fn main() {
    let path = std::env::args().nth(1).expect("usage: dump_fills <file.swf>");
    let data = std::fs::read(&path).expect("read");
    let buf = swf::decompress_swf(&data[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    for tag in &movie.tags {
        if let Tag::DefineShape(shape) = tag {
            for (i, f) in shape.styles.fill_styles.iter().enumerate() {
                match f {
                    FillStyle::LinearGradient(g) | FillStyle::RadialGradient(g) => {
                        let ratios: Vec<u8> = g.records.iter().map(|r| r.ratio).collect();
                        println!(
                            "shape {} fill {}: {} records, ratios {:?}, matrix a={} b={} c={} d={} tx={} ty={}",
                            shape.id, i, ratios.len(), ratios,
                            g.matrix.a.get(), g.matrix.b.get(), g.matrix.c.get(), g.matrix.d.get(),
                            g.matrix.tx.get(), g.matrix.ty.get()
                        );
                    }
                    FillStyle::FocalGradient { gradient, focal_point } => {
                        let ratios: Vec<u8> = gradient.records.iter().map(|r| r.ratio).collect();
                        println!("shape {} fill {}: FOCAL {} records, ratios {:?}, focal {}", shape.id, i, ratios.len(), ratios, focal_point.get());
                    }
                    _ => {}
                }
            }
        }
    }
}
