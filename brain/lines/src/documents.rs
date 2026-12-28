//! The text of a document on a page.

use dardo_text::text::lower;

/// Where a document of Google Docs is written, as its own files call that in each of its languages. Return starts a new
/// line there and never sends, whatever the title of the document around it says: "Questions", "Terminal". A page that
/// calls its chat so gets what is typed there all the same.
#[rustfmt::skip]
pub const TEXTS: &[&str] = &[
    "document content", "contenido del documento", "contenu du document", "inhalt des dokuments",
    "contenuti del documento", "conteúdo do documento", "documentinhoud", "treść dokumentu", "περιεχόμενο εγγράφου",
    "محتوى المستند", "ドキュメントのコンテンツ", "문서 내용", "文档内容", "文件內容", "nội dung tài liệu",
    "contingut del document", "dokumentinhoud", "የሰነድ ይዘት", "съдържание на документа", "দস্তাবেজের সামগ্রী",
    "obsah dokumentu", "dokumentindhold", "dokumendi sisu", "محتوای سند", "asiakirjan sisältö",
    "nilalaman ng dokumento", "દસ્તાવેજ સામગ્રી", "תוכן מסמך", "दस्तावेज़ सामग्री", "sadržaj dokumenta",
    "dokumentum tartalma", "konten dokumen", "innihald skjals", "ಡಾಕ್ಯುಮೆಂಟ್ ಕಂಟೆಂಟ್", "dokumento turinys",
    "dokumenta saturs", "പ്രമാണ ഉള്ളടക്കം", "दस्तऐवज आशय", "kandungan dokumen", "dokumentinnhold",
    "conținutul documentului", "содержание документа", "vsebina dokumenta", "садржај документа", "dokumentinnehåll",
    "maudhui ya hati", "ஆவண உள்ளடக்கம்", "డాక్యుమెంట్ కంటెంట్", "เนื้อหาเอกสาร", "dokümanın içeriği", "вміст документа",
    "دستاویز کا مواد", "sənəd kontenti", "змест дакументу", "cynnwys y ddogfen", "dokumentuaren edukia",
    "contido do documento", "փաստաթղթի բովանդակությունը", "დოკუმენტის ქონთენთი", "құжат контенті", "មាតិកាឯកសារ",
    "ເນື້ອໃນເອກະສານ", "документын контент", "မှတ်တမ်း အကြောင်းအရာ", "कागजात सामग्री", "ਦਸਤਾਵੇਜ਼ ਸਮੱਗਰੀ", "ලේඛන අන්තර්ගතය",
    "okuqukethwe kwedokhumenti",
];

/// By the name that accessibility gives it.
pub fn is_the_text(name: &str) -> bool {
    TEXTS.contains(&lower(name.trim()).as_str())
}
