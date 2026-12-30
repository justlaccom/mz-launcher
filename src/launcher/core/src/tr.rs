//! Les messages affichés par l'interface. Ils partent avec leur phrase française et leurs valeurs, à part,
//! pour que l'interface les traduise : un message enregistré suit ainsi la langue choisie ensuite.
//! La forme est lue par `say` dans `ui/i18n.ts`.

use std::fmt::Display;

const OPEN: char = '\u{2}';
const VALUE: char = '\u{1f}';
const CLOSE: char = '\u{3}';

/// `tr!("« {0} » est absent de {1}", nom, jeu)` : la phrase, dont `{0}`, `{1}`… sont remplacés par les valeurs.
#[macro_export]
macro_rules! tr {
    ($key:literal $(, $value:expr)* $(,)?) => {
        $crate::tr::message($key, &[$(&$value as &dyn ::std::fmt::Display),*])
    };
}

pub fn message(key: &str, values: &[&dyn Display]) -> String {
    let mut out = format!("{OPEN}{key}");
    for value in values {
        out.push(VALUE);
        out.push_str(&value.to_string());
    }
    out.push(CLOSE);
    out
}

/// Le texte en français, tel qu'il se lit sans traduction.
pub fn plain(text: &str) -> String {
    fn read(chars: &mut std::str::Chars, inside: bool) -> Vec<String> {
        let mut parts = vec![String::new()];
        while let Some(c) = chars.next() {
            match c {
                OPEN => {
                    let mut message = read(chars, true).into_iter();
                    let mut sentence = message.next().unwrap_or_default();
                    for (i, value) in message.enumerate() {
                        sentence = sentence.replace(&format!("{{{i}}}"), &value);
                    }
                    parts.last_mut().unwrap().push_str(&sentence);
                }
                VALUE if inside => parts.push(String::new()),
                CLOSE if inside => break,
                other => parts.last_mut().unwrap().push(other),
            }
        }
        parts
    }
    read(&mut text.chars(), false).swap_remove(0)
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn les_valeurs_reprennent_leur_place_meme_imbriquees() {
        let inner = tr!("Il manque : {0}", "Sideload");
        let outer = tr!("{0} a échoué ({1})", "Pack", inner);
        assert_eq!(plain(&format!("Note : {outer}.")), "Note : Pack a échoué (Il manque : Sideload).");
        assert_eq!(plain("sans message"), "sans message");
    }
}
