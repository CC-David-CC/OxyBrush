use glam::Vec3;
use oxy_doc::format;
use oxy_mesh::Mesh;
use oxy_sculpt::{AlphaStamp, BrushSettings, Stroke, StrokeSample, Symmetry};
use std::path::Path;
use std::sync::Arc;

pub(super) fn run(
    input: &Path,
    output: &Path,
    args: &[String],
    export: oxy_io::ExportOptions,
) -> Result<String, String> {
    if super::same_file(input, output) {
        return Err(format!("refusing to overwrite the input file {}", input.display()));
    }
    let flag = |name| super::flag_str(args, name).ok_or_else(|| format!("stamp requires {name} (see usage)"));
    let origin = vector(flag("--origin")?, "--origin")?;
    let direction =
        vector(flag("--direction")?, "--direction")?.try_normalize().ok_or("--direction must have nonzero length")?;
    let radius: f32 = flag("--radius")?.parse().map_err(|_| "--radius must be a positive number")?;
    if radius <= 0.0 || !radius.powi(2).is_finite() {
        return Err("--radius must be a finite positive number".into());
    }
    let strength = super::flag_num(args, "--strength")?.unwrap_or(0.4);
    if !(0.0..=1.0).contains(&strength) {
        return Err("--strength must be between 0 and 1".into());
    }
    let rotation = (super::flag_num(args, "--rotate")?.unwrap_or_default() as f32).to_radians();
    if !rotation.is_finite() {
        return Err("--rotate must be a finite angle".into());
    }
    let alpha = oxy_io::alpha_png::load_alpha_png(Path::new(flag("--alpha")?))?;
    let mut alpha = AlphaStamp::new(Arc::new(alpha));
    alpha.rotation = rotation;
    alpha.up = if direction.dot(Vec3::Y).abs() > 0.98 { Vec3::X } else { Vec3::Y };
    let settings = BrushSettings { radius, strength: strength as f32, front_faces_only: true, ..Default::default() };
    let apply = |mesh: &mut Mesh| -> Result<(), String> {
        let hit = mesh.raycast(origin, direction).ok_or("the stamp ray missed the selected piece")?;
        let normal = if hit.normal.dot(direction) > 0.0 { -hit.normal } else { hit.normal };
        let mut stroke = Stroke::new(settings, Symmetry::default(), false).with_alpha(Some(alpha.clone()));
        let mut touched = false;
        stroke.stamp(mesh, StrokeSample { position: hit.point, normal, pressure: 1.0 }, 6, &mut |_, _| touched = true);
        if !touched {
            return Err("the stamp did not affect any vertices".into());
        }
        Ok(())
    };
    let name = super::flag_str(args, "--piece");
    if is_project(input) {
        if !is_project(output) {
            return Err("use an .oxb output when stamping an .oxb project".into());
        }
        let mut scene = format::load(input).map_err(|e| format!("{}: {e}", input.display()))?;
        let index = piece_index(scene.pieces.iter().map(|p| p.name.as_str()), scene.active, name)?;
        let linked = scene.pieces.iter().any(|p| p.link.is_some_and(|(source, _)| source as usize == index));
        let in_morph = scene.oxymorph.as_ref().is_some_and(|m| m.a as usize == index || m.b as usize == index);
        let piece = scene.pieces.get_mut(index).ok_or("no piece to stamp")?;
        if !piece.visible {
            return Err("the selected piece is hidden".into());
        }
        if piece.multires.is_some()
            || piece.strokes.is_some()
            || piece.link.is_some()
            || linked
            || in_morph
            || piece.spheres.is_some()
            || piece.skin_of.is_some()
            || !piece.tubes.is_empty()
            || piece.cage.is_some()
            || piece.curve.is_some()
        {
            return Err("choose an ordinary single-level piece for the headless stamp".into());
        }
        let mut mesh = Mesh::from_data(piece.mesh.clone());
        apply(&mut mesh)?;
        // Keep original vertex numbering for all other project sections.
        for (&index, position) in mesh.source_vertices().iter().zip(mesh.positions.iter()) {
            piece.mesh.positions[index as usize] = *position;
        }
        if let Some(dir) = output.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        format::save(&scene, output).map_err(|e| format!("{}: {e}", output.display()))?;
        Ok(format!("wrote stamped project {}", output.display()))
    } else {
        let mut pieces = super::load(input)?;
        let index = piece_index(pieces.iter().map(|p| p.name.as_str()), 0, name)?;
        apply(&mut pieces.get_mut(index).ok_or("no piece to stamp")?.mesh)?;
        super::save(&pieces, output, input, export)
    }
}

fn is_project(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case(format::EXTENSION))
}

fn piece_index<'a>(names: impl Iterator<Item = &'a str>, active: usize, name: Option<&str>) -> Result<usize, String> {
    let Some(name) = name else { return Ok(active) };
    let mut matches = names.enumerate().filter(|&(_, candidate)| candidate == name);
    let (first, _) = matches.next().ok_or_else(|| format!("no piece named {name}"))?;
    if matches.next().is_some() {
        return Err(format!("more than one piece is named {name}"));
    }
    Ok(first)
}

fn vector(value: &str, flag: &str) -> Result<Vec3, String> {
    let parsed: Option<Vec<f32>> = value.split(',').map(|part| part.trim().parse().ok()).collect();
    let point = parsed.and_then(|parts| <[f32; 3]>::try_from(parts).ok()).map(Vec3::from_array);
    point.filter(|point| point.is_finite()).ok_or_else(|| format!("{flag} needs three finite coordinates X,Y,Z"))
}
