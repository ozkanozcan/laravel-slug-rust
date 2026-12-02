//! Slugs without any framework: transliteration, a length limit and unique slugs.
//!
//! ```shell
//! cargo run --example plain --no-default-features
//! ```

use laravel_slug::{Locale, SlugOptions, Slugifier};

#[tokio::main(flavor = "current_thread")]
async fn main() -> laravel_slug::Result<()> {
    let turkish = Slugifier::new(SlugOptions::new().locale(Locale::Turkish).max_length(40));

    println!("{}", turkish.slugify("İstanbul'da Çarşı, Şeker ve Öğüt"));
    println!(
        "{}",
        Slugifier::new(SlugOptions::new().locale(Locale::German)).slugify("Über Größe")
    );
    println!("{}", laravel_slug::slugify("Привет, мир!"));

    // Any `SlugLookup` works. A plain list of existing slugs stands in for a database here.
    let existing = vec!["merhaba-dunya".to_owned(), "merhaba-dunya-2".to_owned()];
    let unique = turkish.unique("Merhaba Dünya", &existing).await?;

    println!("{unique}");

    Ok(())
}
