fn main() {
    winresource::WindowsResource::new()
        .set_icon("Zapret.ico")
        .compile()
        .unwrap();
}
