/// Declares a domain type with serde + (under `wasm`) tsify derives.
macro_rules! model {
    ($($item:item)*) => {
        $(
            #[derive(serde::Serialize, serde::Deserialize)]
            #[cfg_attr(feature = "wasm", derive(tsify::Tsify))]
            $item
        )*
    };
}
