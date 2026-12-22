//! A ferry: the desk sells a crossing at the fare of the table.

mod desk;
mod fares;

fn main() {
    println!("{}", desk::ticket(&fares::table::fare(4.0)));
}
