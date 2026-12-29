//! What `signs.rs` knows of a page where money can go out, beside a price and a button that pays. Data only.
//!
//! A word too many costs them one question. Where one is missing, nobody looks at the money: so it holds more than it needs.

use super::misread::A_CARD;

/// Whole words, with their accents or without them.
pub(crate) const SIGNS: &[&str] = &[
    A_CARD,
    "visa|master ?card|maestro|amex|american express|diners|union ?pay|girocard|klarna|afterpay|clearpay|sofort",
    // English
    "prices?|fares?|fees?|cart|basket|bag|trolley|check ?out|sub ?total|amount|coupons?|vouchers?|promo(?:tion(?:al)?)? code",
    "orders?|bookings?|reservations?|charged|total|billing|cvc|cvv|iban|subscri(?:be|ptions?)|memberships?|premium|\
     upgrade|free trial|donations?",
    // Spanish
    "precios?|tarifas?|carrito|cesta|bolsa de la compra|importe|monto|cup[oó]n(?:es)?|c[oó]digo (?:promocional|de descuento)|\
     pedidos?|reservas?|cobraran?|cargo|facturaci[oó]n|suscr[ií]\\w+|suscripci[oó]n(?:es)?|prueba gratis|\
     donaci[oó]n(?:es)?",
    // French
    "prix|tarifs?|panier|montant|sous-total|code promo|bon de r[eé]duction|commandes?|facturation|\
     abonne(?:z|r|ments?)|essai gratuit",
    // German
    "preise?|warenkorb|einkaufswagen|kasse|betrag|zwischensumme|gutschein\\w*|bestellung(?:en)?|\
     buchung(?:en)?|gesamt|abos?|abonn\\w+|probeabo",
    // Portuguese, Catalan, Italian
    "pre[cç]os?|carrinho|sacola|cupom|cup[aã]o|assinaturas?|assinar|preus?|cistella|prezz[oi]|tariff[ae]|carrello|importo|\
     buono sconto|abbonament[oi]|abbonati|ordin[ei]|prenotazion[ei]|encomendas?",
    // Russian
    "цен[аыу]|корзин[аеу]|сумма|итого|купон|промокод|подписк[аиу]|подписаться|заказ\\w*|бронировани[ея]|карт[аыу]",
    // Dardo understands nobody in the next languages, but a shop can speak them. Dutch, Swedish, Danish, Norwegian, Finnish
    "betal(?:en|ing)|betaal|bestel(?:len|ling)?|afrekenen|winkel(?:wagen|mand)(?:je)?|prij(?:s|zen)|bedrag|koop|kopen",
    "betala?|betalning|köpa?|kjøp|køb|beställ(?:a|ning)?|bestill?(?:ing)?|kassan?|varukorg(?:en)?|kundvagn(?:en)?|\
     (?:handle|indkøbs)?kurv(?:en)?|handlevogn(?:en)?|pris(?:er|et)?|belopp|beløb|beløp",
    "maksa|maksu|osta|tilaa|tilaus|ostoskori(?:in)?|kassalle|hin(?:ta|nat)",
    // Polish, Czech, Slovak, Hungarian, Romanian
    "zapłać|płacę|płatność|płatności|kup|kupuj[ęe]|zamów(?:ienie)?|zamawiam|koszyka?|cen[aęy]|kwota|do zapłaty",
    "zaplati[tť]|platb[ay]|koupit|kúpiť|objedna[tť]|objednávk[ay]|ko[šs][íi]ku?|částka|suma",
    "fizet(?:és|ek|éshez)|megrendel(?:és|em)|megveszem|kosár(?:ba)?|összeg|végösszeg",
    "pl[ăa]te[șşs]te|plat[ăa]|cump[ăa]r[ăa]|comand[ăa]|co[șşs](?:ul)?|pre[țţt](?:uri)?",
    // Greek, Turkish, Ukrainian, Bulgarian, Serbian
    "πληρωμ[ήη]|πληρ[ώω]στε|αγορ[άα]|παραγγελ[ίι]α|καλ[άα]θι|τιμ[ήη]|ποσ[όο]",
    "öde|ödeme(?:ye)?|sat[ıi]n al(?:ma)?|sipariş|sepet(?:e|im|iniz)?|fiyatı?|tutar",
    "оплат(?:а|и|ити)|купи(?:ти|ть)?|замов(?:ити|лення)|кошик|цін[аи]|вартість|плащане|плати|поръч(?:ка|ай)|количк[аи]|корпа",
    // Vietnamese, Indonesian, Malay
    "thanh toán|mua|đặt hàng|giỏ hàng|giá|bayar|pembayaran|beli|pesan(?:an)?|keranjang|troli|harga",
];
/// The same, anywhere in the text: Arabic, Hindi, Chinese (simplified, traditional), Japanese, Korean, and what a shop can
/// speak besides.
pub(crate) const SIGNS_ANYWHERE: &[&str] = &[
    "سعر|السلة|سلة|عربة التسوق|الإجمالي|الاجمالي|كوبون|اشتراك|بطاقة",
    "कीमत|मूल्य|कार्ट|कूपन|सदस्यता|कार्ड",
    "价格|價格|购物车|購物車|合计|合計|总计|總計|优惠券|優惠券|订阅|訂閱|订单|訂單|信用卡|银行卡",
    "価格|値段|料金|カート|小計|クーポン|ご注文|カード",
    "가격|요금|장바구니|합계|총액|쿠폰|구독|카드",
    // Thai, Hebrew, Persian, Urdu.
    "ระเงิน|จ่าย|ซื้อ|ตะกร้า|ราคา|תשלום|שלם|קניה|קנייה|קניות|הזמנה|מחיר|پرداخت|خرید|سبد|قیمت|ادائیگی|کارٹ",
];
/// Before what a button does these say nothing: "Yes, confirm", "OK, got it".
pub(crate) const YES: &str = "yes|ok(?:ay)?|done|s[ií]|hecho|listo|vale|oui|ja|sim|да";

/// What a button says that stands on the way: "Accept all cookies", "Agree and continue", "Sign in". Without accents.
pub(crate) const STEPS: &[&str] = &[
    r"\b(?:cookies?|terms|conditions|terminos|condiciones|termos|bedingungen|all|alles?|tod[oa]s?|tout|tutt[oi])\b",
    r"\b(?:continue|next|continuar|seguir|siguiente|continuer|suivant|weiter|continua|doorgaan)$",
    r"^sign (?:in|up|out|on|off)\b|^(?:принять|да)$",
];

/// How shops write money beside a number, before it or behind it: "499 Kč", "kr 1 299". With their capitals, for "Try 2 of
/// 5" is no lira.
pub(crate) const MONEYS: &str = "AED|ARS|AUD|BGN|BOB|BRL|CAD|CHF|CLP|CNY|COP|CRC|CZK|DKK|DOP|EGP|EUR|GBP|GEL|GTQ|HKD|HUF|\
     IDR|ILS|INR|ISK|JPY|KES|KRW|KWD|KZT|MAD|MXN|MYR|NGN|NOK|NZD|PEN|PHP|PKR|PLN|QAR|RON|RSD|RUB|SAR|SEK|SGD|THB|TND|TRY|\
     TWD|UAH|USD|UYU|VND|ZAR|kr|Kr|KR|Kč|Ft|lei|Lei|leva|лв|грн|дин|din|Rs|Rp|RM|TL|Dhs?|DH|S/|ریال|تومان|ريال|درهم|جنيه|دينار|\
     ليرة|ر\\.س|ج\\.م|د\\.إ|บาท";

/// Right behind a yes it lets a payment go: "go ahead with the payment of $500", "confirm the purchase of two tickets". In
/// letters without accents.
pub(crate) const PAYMENT_BEHIND_A_YES: &str = "(?:(?:with|to|and|the|this|that|your|my|con|el|la|los|las|este|esta|ese|esa|\
     tu|su|avec|le|ce|cette|votre|mit|die|der|den|dem|diese|deine|ihre|com|o|a|os|as|esse|essa|amb|il|lo|di|del|al) ){0,3}\
     (?:payments?|purchases?|orders?|transfers?|pagos?|compras?|pedidos?|transferencias?|bizums?|paiements?|achats?|\
     commandes?|virements?|zahlung(?:en)?|kauf|bestellung(?:en)?|uberweisung(?:en)?|pagamentos?|encomendas?|pagaments?|\
     comandes?|pagament[oi]|acquist[oi]|ordin[ei]|оплат[аеуы]|покупк[аеиу]|платеж[аеу]?|заказ[ау]?|перевод[ау]?)";
/// The same, anywhere behind it.
pub(crate) const PAYMENT_BEHIND_A_YES_ANYWHERE: &str = "الدفع|الشراء|التحويل|भुगतान|खरीद|ऑर्डर|付款|支付|购买|購買|下单|下單|转账|轉帳|購入|支払|注文|送金|결제|구매|주문|송금";
