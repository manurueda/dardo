//! The form of a card, and all that stands on one.
//!
//! "Payment method", "Pay faster next time" and "Google Pay" are words for money, and no money goes out where nothing
//! else is said. What else a dialog can say has no end: "Extend your parking", "Total CHF 12.90", "This card was not
//! accepted". So nobody looks for that here. All that a form says is on a list, and a dialog with one word more is
//! something else. So is one that begins with something else than the card: "Mobile data. Payment method".

use std::sync::LazyLock;

use regex::Regex;

use crate::linear::build;
use crate::spoken::plain;
use crate::word_tables::form::{self as tables, Form};
use crate::words::{amounts, before_an_amount};

/// All of it stands on the form of a card, in one of the languages of the tables, and it begins with that card or with
/// a way to pay. Nothing at all does, too.
pub(crate) fn is_of_a_form(text: &str) -> bool {
    static SAYS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        let of = |form: &Form| {
            let begins = [tables::WALLETS, form.is_about].concat().join("|");
            format!("(?:(?:{begins}){NEXT}{})?", any_of(&[form.is_about, form.says]))
        };
        tables::FORMS.iter().map(|form| all_of(&of(form))).collect()
    });
    match without_its_total(text) {
        Some(text) => is_of_a_wallet(&text) && is_one(&SAYS, &text),
        None => is_one(&SAYS, text),
    }
}

/// All of it stands on such a form, or it asks whether to end or to delete something: "Cancel your plan? Your payment
/// method is deleted, too." What that costs is not on the list.
pub(crate) fn is_of_an_end(text: &str) -> bool {
    static SAYS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        let of = |form: &Form| any_of(&[form.is_about, form.says, form.ends]);
        tables::FORMS.iter().map(|form| all_of(&of(form))).collect()
    });
    is_one(&SAYS, text)
}

/// What can stand between two words. No sign of a currency can.
const BETWEEN: &str = r"[^\p{L}\p{N}\p{Sc}%]";
/// A piece ends here.
const NEXT: &str = r"(?:[^\p{L}\p{N}\p{Sc}%]+|$)";

/// As many of these as there are, and of what stands on a form in any language.
fn any_of(pieces: &[&[&str]]) -> String {
    let pieces = [pieces, &[tables::WALLETS, tables::ON_ANY]].concat().concat().join("|");
    format!("(?:(?:{pieces}|{}){NEXT})*", tables::E_MAIL)
}

/// `says`: all of a text, but for the button that closes it before that.
fn all_of(says: &str) -> Regex {
    build(&format!("^{BETWEEN}*(?:(?:{}){BETWEEN}+)*{says}$", tables::CLOSES))
}

fn is_one(ways: &[Regex], text: &str) -> bool {
    let text = plain(text).replace('_', " ");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    ways.iter().any(|way| way.is_match(&text))
}

/// `None`: it does not show one sum, and that as the total.
fn without_its_total(text: &str) -> Option<String> {
    static TOTAL: LazyLock<Regex> = LazyLock::new(|| build(r"(?i)\btotal\s?:?\s*$"));
    let mut sums = amounts(text);
    let sum = sums.next().filter(|_| sums.next().is_none())?;
    let before = before_an_amount(text);
    let total = TOTAL.find(before)?;
    Some(format!(
        "{} {}",
        &text[..total.start()],
        &text[before.len() + sum.len()..]
    ))
}

/// A wallet shows on its own form of a card what the page will cost. It says its name, whose it is, and then comes the
/// card. "Apple Pay, Google Pay, Card" are the ways to pay in a shop, and "Pay securely" stands there, too: "Samsung"
/// may be the shop.
fn is_of_a_wallet(text: &str) -> bool {
    static BEGINS: LazyLock<Regex> = LazyLock::new(|| {
        let card = tables::FORMS
            .iter()
            .flat_map(|form| form.is_about)
            .copied()
            .collect::<Vec<_>>()
            .join("|");
        let (wallets, mail) = (tables::WALLETS.join("|"), tables::E_MAIL);
        build(&format!(
            "^{BETWEEN}*(?:{wallets}){BETWEEN}+(?:{mail}{BETWEEN}+)?(?:{card}){NEXT}"
        ))
    });
    static WALLETS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        tables::WALLETS
            .iter()
            .map(|wallet| build(&format!(r"\b(?:{wallet})\b")))
            .collect()
    });
    let text = plain(text);
    BEGINS.is_match(&text) && WALLETS.iter().filter(|wallet| wallet.is_match(&text)).count() == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All of them at once: who adds a word sees what else that opens.
    fn those<'a>(dialogs: &[&'a str], are: impl Fn(&str) -> bool) -> Vec<&'a str> {
        dialogs.iter().copied().filter(|dialog| are(dialog)).collect()
    }

    /// As such a dialog says it, from its title to its buttons.
    #[test]
    fn a_form_says_what_is_on_the_list() {
        let dialogs = [
            "",
            "Payment method. Card number CVC",
            "× Close. Add a card. Card number CVC",
            "Add a card. Card number, expiry date, security code. Billing address, ZIP code",
            "Name on card. Card number. Your data is always encrypted and we never share it.",
            "Google Pay. Your payment info is stored securely. Card number",
            "Save card? To pay faster next time, save your card and billing address to your account.",
            "Google Pay. Add your card and pay faster in every shop. Total: $25.00",
            "Google Pay Total US$25.00 Add a card Card number",
            "Google Pay ada@example.com Add credit or debit card Card number MM/YY CVC Cardholder name Billing address \
             Spain (ES) Address line 1 Address line 2 (optional) Postal code City Phone number By continuing, you \
             agree to the Google Payments Terms of Service. The Privacy Notice describes how your data is handled. \
             Cancel Save and continue",
            "Add payment method Card information Card number MM / YY CVC 3 digits on the back of your card Country or \
             region United States ZIP Save my card for future payments Cancel Add",
            "Credit card. We accept Visa, Mastercard and American Express. Your card details are encrypted.",
            "Método de pago. Número de tarjeta CVC",
            "Google Pay. Añade tu tarjeta y paga más rápido en todas las tiendas. Total: 25,00 €",
            "Datos de pago. Titular, caducidad. Dirección de facturación",
            "Google Pay ada@example.com Añadir tarjeta de crédito o débito Número de tarjeta MM/AA CVC Nombre del \
             titular Dirección de facturación España (ES) Línea de dirección 1 Código postal Ciudad Provincia Número \
             de teléfono Al continuar, aceptas los Términos del Servicio de Google Payments. El Aviso de Privacidad \
             describe cómo se gestionan tus datos. Cancelar Guardar y continuar",
            "Moyen de paiement. Numéro de carte",
            "Carte de paiement. Adresse de facturation",
            "Ajouter une carte de crédit ou de débit Numéro de carte MM/AA Cryptogramme visuel Nom et prénom Adresse \
             de facturation Code postal Ville Pays Vos données sont chiffrées. En continuant, vous acceptez les \
             conditions d'utilisation. Annuler Enregistrer et continuer",
            "Zahlungsmethode. Kartennummer Prüfziffer",
            "Karte hinzufügen und schneller bezahlen. Kartennummer",
            "Kredit- oder Debitkarte hinzufügen Kartennummer Gültig bis MM/JJ Prüfnummer Name auf der Karte \
             Rechnungsadresse Straße Hausnummer PLZ Ort Ihre Daten werden verschlüsselt gespeichert. Abbrechen \
             Speichern und weiter",
            "Forma de pagamento. Número do cartão",
            "Adicionar cartão de crédito ou débito Número do cartão Validade CVV Nome do titular Endereço de cobrança \
             CEP Cidade Estado Seus dados são criptografados. Cancelar Salvar e continuar",
            "Metodo di pagamento. Numero della carta",
            "Aggiungi una carta di credito o di debito Numero della carta Scadenza Codice di sicurezza Titolare \
             Indirizzo di fatturazione CAP Città I tuoi dati sono protetti. Annulla Salva e continua",
        ];
        assert_eq!(those(&dialogs, |dialog| !is_of_a_form(dialog)), [""; 0]);
        // Whoever deletes something there has nothing to pay in the end.
        let has_a_total = |dialog: &str| amounts(dialog).next().is_some();
        assert_eq!(
            those(&dialogs, |dialog| is_of_an_end(dialog) == has_a_total(dialog)),
            [""; 0]
        );
    }

    /// Whoever saves a card there may pay with it, and none of these has a word for that which others have as well.
    #[test]
    fn whatever_says_one_word_more_is_no_form() {
        let dialogs = [
            // The last card did not pay.
            "Your payment method was rejected. Add another card to keep your service. Card number CVC",
            "Your payment method is not accepted. Card number CVC",
            "Your payment method has expired. Add a card to restore your account. Card number CVC",
            "We could not verify your payment method. Card number CVC",
            "Payment failed. Card number CVC",
            // What for.
            "Add a payment method to continue. Card number CVC",
            "Add a payment method to keep your account. Card number CVC",
            "Add a payment method to add a phone number. Card number CVC",
            "Add phone number. Payment method Card number CVC",
            "Add credit Card number CVC. Billing address",
            "Add credit Payment method Card number CVC",
            // What is bought.
            "Extend your parking by one hour. Payment method Card number CVC",
            "Start Pro today. Payment method Card number CVC",
            "12 months of Pro. Payment method Card number CVC",
            "Storage. Payment method Card number CVC",
            "Place your bet. Payment method Card number CVC",
            // It is paid later, or bit by bit.
            "Pay securely in 3 parts. Card number CVC",
            "Get it today with easy payments. Card number CVC",
            "We use this card. Card number CVC",
            "We use this card for all future payments. Card number CVC",
            "This card is for all future payments. Card number CVC",
            "We debit your payment method on the 1st. Card number CVC",
            "Payment method, billed each month. Card number CVC",
            // To whom.
            "Payment details. Recipient Ana. Address Main Street 1. Reference Dinner",
            // Every way to write a sum.
            "Total EUR 12.90. Payment method Card number CVC",
            "Total 99 kr. Payment method Card number CVC",
            "Total Rs. 499. Payment method Card number CVC",
            "Total 12.90. Payment method Card number CVC",
            "Payment method, 5 %. Card number CVC",
            "Payment method. Card number CVC. Total $25.00",
            "Google Pay. Card number. Total $25.00, then $9.99",
            "2@9.99. Payment method Card number CVC",
            // These are the ways to pay in a shop, and "Samsung" may be the shop.
            "Google Pay Card PayPal. Card number CVC. Total $25.00",
            "Apple Pay Google Pay Card number CVC Total $25.00",
            "Google Pay Card number CVC Amazon Pay Total $25.00",
            "Samsung Pay securely Total $499.00 Card number CVC",
            "Google Pay. Total $25.00. Your phone. Card number CVC",
            "Google Pay. Card number CVC. Total $25.00. Your phone",
            // In the other languages.
            "Tu método de pago ha caducado. Añade otra tarjeta para seguir con tu servicio. Número de tarjeta CVC",
            "Tu método de pago no es válido. Número de tarjeta CVC",
            "Añade un método de pago para reactivar tu cuenta. Número de tarjeta CVC",
            "Usamos esta tarjeta para tus próximos pagos. Número de tarjeta CVC",
            "Amplía el aparcamiento una hora. Método de pago Número de tarjeta CVC",
            "Empieza Pro hoy. Método de pago Número de tarjeta CVC",
            "Paga fácil en 3 veces. Número de tarjeta CVC",
            "Añade un número de teléfono. Método de pago Número de tarjeta CVC",
            "Total EUR 12,90. Método de pago Número de tarjeta CVC",
            "Votre moyen de paiement n'est plus valide. Numéro de carte",
            "Commencez Pro aujourd'hui. Moyen de paiement Numéro de carte",
            "Payez plus facilement en 3 fois. Numéro de carte",
            "Le reste est pris sur votre moyen de paiement. Numéro de carte",
            "Passer commande. Moyen de paiement Numéro de carte",
            "Sicher bezahlen in 14 Tagen. Kartennummer",
            "Einfacher bezahlen in 3 Teilen. Kartennummer",
            "Wir nutzen diese Karte für zukünftige Zahlungen. Kartennummer",
            "Guthaben hinzufügen. Zahlungsmethode Kartennummer",
            "Sua forma de pagamento não é válida. Número do cartão",
            "Pague fácil em 3 vezes. Número do cartão",
            "Usamos este cartão para os próximos pagamentos. Número do cartão",
            "Il pagamento parte oggi. Numero della carta",
            "Usiamo questa carta per i prossimi pagamenti. Numero della carta",
            "12 mesi di Pro. Metodo di pagamento Numero della carta",
            // And in one that the tables do not have.
            "Способ оплаты. Номер карты",
            "支払い方法 カード番号",
        ];
        for says in [is_of_a_form, is_of_an_end] {
            assert_eq!(those(&dialogs, says), [""; 0]);
        }
        // With a card that they have already one pays.
        assert!(!is_of_a_form("Payment method Visa ending in 4242"));
    }

    /// Each word of these can stand on a form, and together they are what somebody buys.
    #[test]
    fn whatever_begins_with_something_else_than_the_card_is_no_form() {
        for (form, headings) in [
            (
                "Payment method. Card number CVC",
                &[
                    "Mobile data",
                    "Phone number",
                    "Phone number. Country United States. City",
                    "Line 2",
                    "Your phone",
                    "Your phone will be protected",
                    "Private and secure online on all your devices",
                    "Your data is stored securely online",
                    "Data in Spain",
                    "Visa United States",
                    "Discover Spain",
                    "An address in the United States",
                    "Your apartment in the city",
                    "Suite",
                    "Your cards",
                    "Pay securely online",
                    "Your payment method expires. Add another card",
                    "From account To account Date",
                    "Company name",
                ][..],
            ),
            (
                "Método de pago. Número de tarjeta CVC",
                &[
                    "Seguro de móvil",
                    "El seguro de tu móvil",
                    "Seguro de tu tarjeta",
                    "Seguro del piso",
                    "Datos del móvil",
                    "Datos en España",
                    "Línea 2",
                    "Número de teléfono",
                    "Tu móvil, protegido",
                    "Seguro y privado en todos tus dispositivos",
                    "De la cuenta A la cuenta Fecha",
                    "Vencimiento",
                    "Tu empresa",
                    "Tus tarjetas",
                ],
            ),
            (
                "Moyen de paiement. Numéro de carte",
                &[
                    "Données de votre mobile",
                    "Ligne 2",
                    "Un portable",
                    "Votre portable protégé",
                    "Numéro de téléphone",
                    "Vos cartes",
                ],
            ),
            (
                "Zahlungsmethode. Kartennummer",
                &[
                    "Ihre Karten",
                    "Weitere Karten hinzufügen",
                    "Karten Datum Ort",
                    "Ihre Nummer",
                    "Ihre Daten, sicher gespeichert",
                ],
            ),
            (
                "Forma de pagamento. Número do cartão",
                &[
                    "Seguro Cartão Protegido",
                    "Seguro do celular",
                    "Seguro do dispositivo",
                    "Dados do celular",
                    "Linha 2",
                    "Da conta Na conta Data de vencimento",
                ],
            ),
            (
                "Metodo di pagamento. Numero della carta",
                &["Dati del telefono", "Un telefono", "Telefono protetto", "Il tuo numero"],
            ),
        ] {
            assert!(is_of_a_form(form), "{form}");
            for heading in headings {
                assert!(!is_of_a_form(&format!("{heading}. {form}")), "{heading}. {form}");
            }
        }
        // Nor does one of those stand on it anywhere else.
        for more in [
            "Mobile data",
            "Your phone",
            "Line 2",
            "Seguro de móvil",
            "Un portable",
            "Ihre Karten",
        ] {
            assert!(
                !is_of_a_form(&format!("Payment method. {more}. Card number CVC")),
                "{more}"
            );
        }
    }

    #[test]
    fn an_end_costs_nothing_where_only_the_end_is_told() {
        let for_nothing = [
            "Cancel your plan? Your payment method is deleted, too.",
            "Your payment method stays in your account.",
            "Remove this card? Visa ending in 4242",
            "Are you sure you want to delete your account? You'll lose access to all your files. This can't be undone.",
            "Tu método de pago se queda en tu cuenta.",
            "¿Eliminar esta tarjeta? Visa terminada en 4242",
            "¿Seguro que quieres cancelar tu suscripción? No se puede deshacer.",
            "Votre moyen de paiement reste dans votre compte.",
            "Möchten Sie die Karte wirklich löschen? Mastercard endet auf 4444",
            "Sua forma de pagamento fica na sua conta.",
            "Il tuo metodo di pagamento resta nel tuo account.",
        ];
        assert_eq!(those(&for_nothing, |dialog| !is_of_an_end(dialog)), [""; 0]);
        let for_money = [
            "If you cancel now, the remaining months are taken from your payment method.",
            "We debit your payment method for the remaining months.",
            "The rest of the contract is collected from your payment method.",
            "You will be charged for the rest of the year. Payment method Visa ending in 4242",
            "This cannot be refunded. Nothing goes back to your payment method.",
            "Cancel your plan? The fee is taken from your payment method.",
            "Si cancelas ahora, cargaremos los meses que quedan en tu método de pago.",
            "El resto del contrato se carga en tu método de pago.",
            "Tendrás que abonar los meses que quedan. Método de pago Visa",
            "Devuelve el router o se cargará en tu método de pago.",
            "Les mois restants seront débités de votre moyen de paiement.",
            "Le solde est dû maintenant. Moyen de paiement Visa",
            "Os meses restantes serão debitados da sua forma de pagamento.",
            "O saldo vence hoje. Forma de pagamento Visa",
            "Il resto viene prelevato dal tuo metodo di pagamento.",
            "Il saldo scade oggi. Metodo di pagamento Visa",
            // They are rid of these for money.
            "Remove ads",
            "Remove limits",
            "Quitar anuncios",
        ];
        assert_eq!(those(&for_money, is_of_an_end), [""; 0]);
    }
}
