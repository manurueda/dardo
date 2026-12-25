use crate::list::Texts;

pub const TEXTS: Texts = Texts {
    title: "Mi lista",
    more: |count| format!("{count} más"),
    step: |at, all| format!("{at} de {all}"),
    empty: "No tienes nada en tu lista",

    several: |done| format!("{done} hechos"),
    over: |done, all| format!("Listo: {done} de {all} hechos"),
    waits: "Espera tu sí",
    stopped: "Parado: di «sigue»",

    open: "Ver la lista",
    hide: "Ocultarla hasta que algo cambie",
    close: "Cerrar la lista",

    in_corner: "Mostrar mi lista en la esquina",
};
