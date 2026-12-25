//! cargo run --release --example make -- portrait.jpg face.masc

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut paths = std::env::args().skip(1);
    let (Some(photo), Some(out)) = (paths.next(), paths.next()) else { return Err("make <photo> <face.masc>".into()) };
    let face = mascaron_maker::make(&std::fs::read(photo)?, &mascaron_maker::Options::default())?;
    std::fs::write(out, &face.masc)?;
    println!("{} dots from a face {} pixels tall", face.dots, face.height);
    face.changes.iter().for_each(|c| println!("- {c}"));
    face.notes.iter().for_each(|n| println!("Note: {n}"));
    Ok(())
}
