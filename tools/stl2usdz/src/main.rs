//! stl2usdz: ASCII STL in millimetres -> USDZ that AR Quick Look places on a wall.
//!
//! Usage: stl2usdz <in.stl> <out.usdz> [r,g,b]
//! The model's +Y is up and +Z points out of the wall (its back sits at z = 0).

use std::{env, fmt::Write as _, fs, io::Write, process::ExitCode};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn parse_stl(text: &str) -> Vec<[f32; 3]> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("vertex "))
        .map(|rest| {
            let mut it = rest
                .split_whitespace()
                .map(|v| v.parse::<f32>().unwrap_or(0.0));
            [
                it.next().unwrap_or(0.0),
                it.next().unwrap_or(0.0),
                it.next().unwrap_or(0.0),
            ]
        })
        .collect()
}

fn face_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 0.0 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn usda(verts: &[[f32; 3]], color: [f32; 3]) -> String {
    let tris = verts.len() / 3;
    let mut pts = String::new();
    for v in verts {
        let _ = write!(pts, "({},{},{}),", v[0], v[1], v[2]);
    }
    // One flat normal per triangle, repeated for its three corners (faceVarying).
    let mut nrm = String::new();
    for t in verts.as_chunks::<3>().0 {
        let n = face_normal(t[0], t[1], t[2]);
        for _ in 0..3 {
            let _ = write!(nrm, "({},{},{}),", n[0], n[1], n[2]);
        }
    }
    let counts = vec!["3"; tris].join(",");
    let idx = (0..tris * 3)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"#usda 1.0
(
    defaultPrim = "Case"
    metersPerUnit = 0.001
    upAxis = "Y"
)

def Xform "Case" (
    kind = "component"
    prepend apiSchemas = ["Preliminary_AnchoringAPI"]
)
{{
    uniform token preliminary:anchoring:type = "plane"
    uniform token preliminary:planeAnchoring:alignment = "vertical"

    def Mesh "Body" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {{
        uniform bool doubleSided = 0
        normal3f[] normals = [{nrm}] (
            interpolation = "faceVarying"
        )
        int[] faceVertexCounts = [{counts}]
        int[] faceVertexIndices = [{idx}]
        point3f[] points = [{pts}]
        uniform token subdivisionScheme = "none"
        rel material:binding = </Case/Mat>
    }}

    def Material "Mat"
    {{
        token outputs:surface.connect = </Case/Mat/Surface.outputs:surface>
        def Shader "Surface"
        {{
            uniform token info:id = "UsdPreviewSurface"
            color3f inputs:diffuseColor = ({r}, {g}, {b})
            float inputs:roughness = 0.6
            token outputs:surface
        }}
    }}
}}
"#,
        r = color[0],
        g = color[1],
        b = color[2],
    )
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        return Err("usage: stl2usdz <in.stl> <out.usdz> [r,g,b]".into());
    }
    let color = match args.get(3) {
        Some(c) => {
            let v: Vec<f32> = c.split(',').filter_map(|x| x.parse().ok()).collect();
            if v.len() != 3 {
                return Err("color must be r,g,b in 0..1".into());
            }
            [v[0], v[1], v[2]]
        }
        None => [0.95, 0.95, 0.93],
    };
    let text = fs::read_to_string(&args[1]).map_err(|e| format!("{}: {e}", args[1]))?;
    let verts = parse_stl(&text);
    if verts.is_empty() || !verts.len().is_multiple_of(3) {
        return Err("no triangles found (ASCII STL expected)".into());
    }
    let file = fs::File::create(&args[2]).map_err(|e| format!("{}: {e}", args[2]))?;
    let mut zip = ZipWriter::new(file);
    // USDZ: uncompressed entries, data aligned to 64 bytes.
    let opts = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .with_alignment(64);
    zip.start_file("case.usda", opts)
        .map_err(|e| e.to_string())?;
    zip.write_all(usda(&verts, color).as_bytes())
        .map_err(|e| e.to_string())?;
    zip.finish().map_err(|e| e.to_string())?;
    eprintln!("{} triangles -> {}", verts.len() / 3, args[2]);
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("stl2usdz: {e}");
            ExitCode::FAILURE
        }
    }
}
