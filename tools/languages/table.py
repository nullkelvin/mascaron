"""The languages: where their pronunciations come from and what is special about them.

dic     pronunciation dictionaries: w:… from WikiPron, i:… from ipa-dict. The first one teaches, the others help to judge
freq    how often words are used: wf:… from wordfreq, ul:… from Unilex, tnc from the Thai National Corpus
num     the CLDR rules for number words
units   how big numbers are grouped: west 1,000, india 1,00,000, east 1,0000
accent  the stressed syllable when the spelling doesn't show it: 1 the first, -1 the last, -2 the last but one
faint   the weight of words that no dictionary confirms
gain    how many words a rule must put right
say     everyday words whose usual reading the dictionaries don't put first
open    an apostrophe separates words, as in l'homme
lexicon how many common words go on the list even if the rules know them, to find where words begin in a row of letters
solid   written without spaces between words
percent, and   how these signs are read"""

L = dict
LANGUAGES = {
    "en": L(name="English", own="English", dic=["i:en_US"], freq="wf:en", num="en", gain=7, listed=1500, percent="percent", also="and",
             common="the to and of a in is you that it for on with this was be are have not i my we what your at do but so if he they she can just me all like as from will there know about out get one up when hello",
             say="the:ðə a:ə to:tu and:ænd of:əv for:fɔɹ from:fɹʌm was:wʌz what:wʌt because:bɪkɔz most:moʊst really:ɹiəli your:jɔɹ on:ɔn"),
    "zh": L(name="Chinese (Mandarin)", own="中文", dic=["pinyin"], freq="wf:zh", num="zh", units="east", solid=True, percent="百分", also="和"),
    "hi": L(name="Hindi", own="हिन्दी", dic=["w:hin_deva_broad"], freq="wf:hi", num="hi", units="india", percent="प्रतिशत", also="और"),
    "es": L(name="Spanish", own="Español", dic=["w:spa_latn_la_broad", "i:es_MX"], freq="wf:es", num="es", accent=-2, marks="áéíóú", percent="por ciento", also="y",
             say="el:el la:la los:los las:las de:de del:del"),
    "ar": L(name="Arabic", own="العربية", dic=["i:ar", "w:ara_arab_broad"], freq="wf:ar", num="ar", listed=5000, accent=-2, percent="بالمئة", also="و"),
    "fr": L(name="French", own="Français", dic=["w:fra_latn_broad", "i:fr_FR"], freq="wf:fr", num="fr", open=True, accent=-1, percent="pour cent", also="et",
             say="de:də le:lə je:ʒə ce:sə se:sə que:kə ne:nə me:mə te:tə est:ɛ et:e les:le des:de ces:se mes:me tes:te ses:se c:s d:d j:ʒ l:l m:m n:n s:s t:t qu:k jusqu:ʒyskə lorsqu:lɔʁskə puisqu:pɥiskə quelqu:kɛlkə aujourd:oʒuʁd hui:ɥi y:i un:œ en:ɑ on:ɔ plus:ply tous:tu il:il ils:il elle:ɛl"),
    "bn": L(name="Bengali", own="বাংলা", dic=["g:bn", "w:ben_beng_dhaka_broad", "w:ben_beng_rarh_broad"], freq="wf:bn", num="bn", units="india", percent="শতাংশ", also="এবং",
             say="সদস্য:ʃɔdoʃʃo সময়ের:ʃɔmoeɾ সমূহ:ʃomuho কোন:kon সাথে:ʃatʰe সেই:ʃei সময়:ʃɔmoe সব:ʃɔb সরকার:ʃɔɾkaɾ"),
    "pt": L(name="Portuguese (Brazil)", own="Português", dic=["w:por_latn_bz_broad", "i:pt_BR"], freq="wf:pt", num="pt", accent=-2, marks="áéíóúâêô", percent="por cento", also="e",
             say="de:dʒi que:ki e:i o:u os:us a:a as:as do:du dos:dus no:nu nos:nus se:si me:mi te:tʃi lhe:ʎi com:ko por:poʁ ser:seʁ ter:teʁ ver:veʁ fazer:fazeʁ mais:majs mas:mas este:estʃi ele:eli eles:elis depois:depojs dois:dojs porque:poʁke"),
    "id": L(name="Indonesian", own="Bahasa Indonesia", dic=["w:ind_latn_broad", "w:msa_latn_broad"], freq="wf:id", num="id", accent=-2, percent="persen", also="dan"),
    "ur": L(name="Urdu", own="اردو", dic=["w:urd_arab_broad", "w:urd_arab_narrow"], freq="wf:ur", num="ur", units="india", gain=2, listed=4000, percent="فیصد", also="اور",
             say="سو:sɔː و:oː بہت:bəɦʊt طرح:təɾɑː ہے:ɦɛː ہیں:ɦɛː ہوں:ɦuː ہو:ɦoː یہ:jeː وہ:woː میں:meː اور:ɔːɾ کہ:ke نہ:nə کے:keː کی:kiː کا:kɑː کو:koː نے:neː سے:seː پر:pəɾ کیا:kjɑː لہذا:lɪɦɑːzɑː گے:ɡeː گی:ɡiː گا:ɡɑː لیے:lɪjeː لئے:lɪjeː"),
    "ru": L(name="Russian", own="Русский", dic=["w:rus_cyrl_narrow"], freq="wf:ru", num="ru", point="запятая", accent=-2, percent="процентов", also="и",
             say="его:jɪvo того:tɐvo сша:sʂɨa ничего:nɪtɕɪvo сегодня:sɪvodnʲə что:ʂto без:bʲɪz"),
    "de": L(name="German", own="Deutsch", dic=["i:de", "w:deu_latn_broad"], freq="wf:de", num="de", percent="Prozent", also="und"),
    "ja": L(name="Japanese", own="日本語", dic=["openjtalk"], freq="wf:ja", num="ja", units="east", gain=2, listed=6000, span=4, solid=True, percent="パーセント", also="と"),
    "pcm": L(name="Nigerian Pidgin", own="Naijá", dic=["i:en_US"], freq="ul:pcm", num="en", percent="percent", also="and"),
    "arz": L(name="Egyptian Arabic", own="مصرى", dic=["w:arz_arab_broad", "w:arz_arab_narrow"], freq="wf:ar", num="ar", accent=-2, percent="فى المية", also="و"),
    "mr": L(name="Marathi", own="मराठी", dic=["w:mar_deva_broad", "w:mar_deva_narrow"], freq="ul:mr", num="mr", units="india", faint=1, gain=2, percent="टक्के", also="आणि"),
    "vi": L(name="Vietnamese", own="Tiếng Việt", dic=["i:vi_N"], freq="wf:vi", num="vi", percent="phần trăm", also="và"),
    "te": L(name="Telugu", own="తెలుగు", dic=["w:tel_telu_broad", "w:tel_telu_narrow"], freq="ul:te", num="te", units="india", faint=1, gain=2, percent="శాతం", also="మరియు"),
    "sw": L(name="Swahili", own="Kiswahili", dic=["i:sw", "w:swa_latn_broad"], freq="ul:sw", num="sw", gain=8, listed=0, accent=-2, percent="asilimia", also="na"),
    "ha": L(name="Hausa", own="Hausa", dic=["w:hau_latn_broad", "w:hau_latn_narrow"], freq="ul:ha", num="ha", percent="cikin ɗari", also="da"),
    "tr": L(name="Turkish", own="Türkçe", dic=["w:tur_latn_broad"], freq="wf:tr", num="tr", accent=-1, percent="yüzde", also="ve",
             say="böyle:bœjle yok:jok"),
    "pnb": L(name="Punjabi (Pakistan)", own="پنجابی", dic=["w:pan_arab_broad", "w:pan_arab_narrow"], freq="wf:ur", num="ur", units="india", gain=2, percent="فیصد", also="تے",
             say="سو:sɔː نو:nɔː ہے:ɦɛː نال:naːl جگ:dʒəɡ مل:mɪl شہر:ʃɛːɾ ہن:ɦʊn تے:teː دا:daː دی:diː دے:deː نوں:nuː"),
    "tl": L(name="Tagalog", own="Tagalog", dic=["w:tgl_latn_broad"], freq="wf:fil", num="fil", accent=-2, percent="porsiyento", also="at"),
    "ta": L(name="Tamil", own="தமிழ்", dic=["w:tam_taml_narrow", "w:tam_taml_broad"], freq="wf:ta", num="ta", units="india", faint=1, gain=2, percent="சதவீதம்", also="மற்றும்"),
    "yue": L(name="Cantonese", own="粵語", dic=["i:yue"], freq="wf:zh", num="yue", units="east", words=60000, solid=True, percent="百分", also="同"),
    "wuu": L(name="Shanghainese (Wu)", own="吴语", dic=["w:wuu_hani_shanghai_broad"], freq="wf:zh", num="zh", units="east", solid=True, percent="百分", also="搭"),
    "fa": L(name="Persian", own="فارسی", dic=["i:fa", "w:fas_arab_broad", "w:fas_arab_narrow"], freq="wf:fa", num="fa", gain=2, listed=4000, accent=-1, percent="درصد", also="و",
             say="به:be که:ke بود:buːd می:miː خود:xod چه:tʃe نه:næ کار:kɒːɾ اون:uːn ای:ej این:iːn اگه:æɡe او:uː مورد:moːɾed نیست:niːst کنید:konid روی:ruːje سر:sæɾ حالا:hɒːlɒː ولی:væliː کن:kon حال:hɒːl زندگی:zendeɡiː ی:je مثل:mesle زمان:zæmɒːn بدون:beduːne عنوان:onvɒːn کنه:kone و:væ را:ɾɒː تا:tɒː ما:mɒː شما:ʃomɒː آن:ɒːn یک:jek هم:hæm هر:hæɾ شود:ʃævæd کند:konæd کرد:kæɾd باید:bɒːjæd است:æst هستند:hæstænd زبان:zæbɒːn شرایط:ʃæɾɒːjet المللی:olmelæliː بین:bejn من:mæn تو:to از:æz با:bɒː برای:bæɾɒːje ایران:iːɾɒːn"),
    "ko": L(name="Korean", own="한국어", dic=["w:kor_hang_narrow", "i:ko"], freq="wf:ko", num="ko", units="east", glued=True, percent="퍼센트", also="앤드"),
    "am": L(name="Amharic", own="አማርኛ", dic=["w:amh_ethi_broad"], freq="ul:am", num="am", faint=2, gain=2, percent="በመቶ", also="እና"),
    "th": L(name="Thai", own="ไทย", dic=["w:tha_thai_broad"], freq="tnc", num="th", units="thai", lexicon=6000, gain=4, words=45000, span=4, solid=True, percent="เปอร์เซ็นต์", also="และ"),
    "jv": L(name="Javanese", own="Basa Jawa", dic=["g:jv"], freq="ul:jv", num="jv", accent=-2, percent="persen", also="lan"),
    "it": L(name="Italian", own="Italiano", dic=["w:ita_latn_broad"], freq="wf:it", num="it", open=True, accent=-2, marks="àèéìòù", percent="per cento", also="e",
             say="c:tʃ d:d l:l s:s m:m n:n t:t v:v un:un dell:dell all:all nell:nell dall:dall sull:sull quell:kwell quest:kwest e:e è:ɛ o:o"),
    "gu": L(name="Gujarati", own="ગુજરાતી", dic=["w:guj_gujr_broad"], freq="ul:gu", num="gu", units="india", faint=1, gain=2, percent="ટકા", also="અને",
             say="છે:tʃe છ:tʃə છું:tʃu છો:tʃo"),
    "kn": L(name="Kannada", own="ಕನ್ನಡ", dic=["w:kan_knda_broad"], freq="ul:kn", num="kn", units="india", faint=1, gain=2, percent="ಶೇಕಡಾ", also="ಮತ್ತು"),
    "ro": L(name="Romanian", own="Română", dic=["i:ro", "w:ron_latn_broad", "w:ron_latn_narrow"], freq="wf:ro", num="ro", accent=-2, percent="la sută", also="și"),
    "pl": L(name="Polish", own="Polski", dic=["w:pol_latn_broad"], freq="wf:pl", num="pl", accent=-2, percent="procent", also="i"),
    "uk": L(name="Ukrainian", own="Українська", dic=["w:ukr_cyrl_narrow"], freq="wf:uk", num="uk", point="кома", accent=-2, percent="відсотків", also="і"),
    "nl": L(name="Dutch", own="Nederlands", dic=["w:nld_latn_broad", "i:nl"], freq="wf:nl", num="nl", percent="procent", also="en"),
    "el": L(name="Greek", own="Ελληνικά", dic=["w:ell_grek_broad"], freq="wf:el", num="el", accent=-2, marks="άέήίόύώ", percent="τοις εκατό", also="και"),
    "cs": L(name="Czech", own="Čeština", dic=["w:ces_latn_narrow"], freq="wf:cs", num="cs", percent="procent", also="a"),
    "hu": L(name="Hungarian", own="Magyar", dic=["w:hun_latn_narrow"], freq="wf:hu", num="hu", percent="százalék", also="és"),
    "sv": L(name="Swedish", own="Svenska", dic=["i:sv", "w:swe_latn_broad"], freq="wf:sv", num="sv", percent="procent", also="och",
             say="dom:dɔmː de:dɔmː dem:dɛmː och:ɔkː jag:jɑː det:deː är:ɛːr att:atː i:iː göra:jøːra säga:sɛjːa ta:tɑː se:seː bli:bliː gå:ɡoː ha:hɑː få:foː ge:jeː"),
}
