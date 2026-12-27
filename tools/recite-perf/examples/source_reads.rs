//! Tries each dialogue source the cases measure on this build, one JSON line for each.
#[path = "../benches/support/bound_sources.rs"]
mod bound_sources;

use recite_benchmarks::BenchmarkFixture;
use recite_benchmarks::preview::PreviewProject;
use recite_perf::SourceRead;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut reads = Vec::new();
    for fixture in BenchmarkFixture::selected_from_env()? {
        reads.push(SourceRead {
            bench: "workflows".to_owned(),
            case: match fixture {
                BenchmarkFixture::Synthetic(scale) => scale.as_str(),
                BenchmarkFixture::RealisticV1Pack => "realistic",
            }
            .to_owned(),
            source: fixture.as_str().to_owned(),
            refusal: PreviewProject::load(fixture)
                .err()
                .map(|error| error.to_string()),
        });
    }
    for (case, asset) in [
        ("authored_64", bound_sources::authored_asset()),
        ("plural_64", bound_sources::plural_asset()),
    ] {
        reads.push(SourceRead {
            bench: "bound_text".to_owned(),
            case: case.to_owned(),
            source: format!("bound_text:{case}"),
            refusal: asset.err(),
        });
    }
    for read in reads {
        println!("{}", serde_json::to_string(&read)?);
    }
    Ok(())
}
