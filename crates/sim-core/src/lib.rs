mod aircraft;
mod atmosphere;
mod flight;

pub use aircraft::{AircraftDef, FlapDetent, Propulsion};
pub use atmosphere::{density, density_ratio, G};
pub use flight::{Aircraft, Controls, Start, State, Touchdown};
