#[tokio::main]
async fn main() {
    if let Err(err) = saveadish_server::run().await {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
