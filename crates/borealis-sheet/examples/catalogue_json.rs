//! Prints the sheet layout block catalogue as JSON (the app's `layout_catalogue` shape), for the
//! UI's mock catalogue: `cargo run -p borealis-sheet --example catalogue_json > catalogue.json`.

fn main() {
    print!("{}", borealis_sheet::sheet_layout::catalogue_json());
}
