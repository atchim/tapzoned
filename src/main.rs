fn main() {
  if let Err(err) = tapzoned::run() {
    eprintln!("tapzoned: {err}");
    std::process::exit(1);
  }
}
