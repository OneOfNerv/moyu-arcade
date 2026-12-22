use std::{env, io, net::TcpListener};

fn main() -> io::Result<()> {
    let address = env::args().nth(1).unwrap_or_else(|| shared::ADDRESS.into());
    if matches!(address.as_str(), "--help" | "-h") {
        println!(
            "moyu棋牌 · 服务端 [监听地址:端口]    默认 {}",
            shared::ADDRESS
        );
        return Ok(());
    }
    let listener = TcpListener::bind(address)?;
    println!("moyu棋牌 · 服务端已启动  {}", listener.local_addr()?);
    server::serve(listener)
}
