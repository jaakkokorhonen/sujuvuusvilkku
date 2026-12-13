//! Tuottaa tieverkon Rust-koodista DOT-mallin yhdestä kohteesta ja vertaa sitä suunnitelmaan.
//!
//! Käyttö: generoi-dot SRC KOHDE.json SUUNNITELMA.dot GENEROITU.dot [RELEASE]
//!        generoi-dot kuva KOHDE.json SPEKSI.md
//!
//! GitHub ei piirrä DOT-lohkoa Markdownissa, joten speksi näyttää suunnitelman SVG-kuvana, jonka polku on kohteen
//! kentässä suunnitelma_kuva. Alikomento kuva piirtää sen Graphvizin dot-ohjelmalla speksin DOT-lohkosta ja kirjoittaa
//! kuvaan lohkon tiivisteen. Vertailu pysähtyy paluuarvolla 2, jos kuvan tiiviste ei vastaa speksin lohkoa, jotta
//! kuva ei jää vanhaksi.
//!
//! Mallit ovat kaksi eri asiaa:
//! - Suunnitelma on käsin tehty DOT, joka kirjoitetaan speksiin ennen toteutusta. SUUNNITELMA on joko DOT-tiedosto
//!   tai speksin Markdown-tiedosto. Markdownista luetaan ensimmäinen ```dot-lohko otsikon jälkeen, jonka teksti on
//!   kohteen kentässä suunnitelma_osio, jotta suunnitelma on vain speksissä.
//! - Generoitu DOT tuotetaan jokaisesta releasesta, ja se näyttää toteutuneen lopputuloksen. RELEASE, esimerkiksi
//!   commit tai tagi, kirjoitetaan tiedoston otsakkeeseen.
//! Releasen jälkeen tulostetaan ero: kaaret, jotka toteutuivat ilman suunnitelmaa, suunnitellut kaaret, jotka eivät
//! toteutuneet, ja järjestyserot. Ero ei ole virhe vaan suunnitelman ja toteutuksen vertailu. Paluuarvo on 1,
//! jos eroja on, ja 2, jos kohde on virheellinen tai työkalu ei löydä kohteesta yhtään tapahtumaa.
//!
//! - Rust-koodi jäsennetään syn-kirjastolla. Funktion rajat, kutsut, `let x = format!(..)`-rivit ja
//!   SQL-merkkijonot, myös format!-makron sisällä, luetaan syntaksipuusta.
//! - SQL jäsennetään sqlparserin DuckDB-murteella. Kirjoitukset ovat CREATE TABLE-, INSERT-, DELETE- ja
//!   DROP TABLE -lauseiden kohteet. Luvut ovat lauseen muut relaatiot. Appender-kutsu on kirjoitus.
//! - format!-parametrit ratkaistaan kutsukohdan merkkijonoargumenteista ja funktion let-riveistä. Ratkaisematon
//!   parametri korvataan tunnisteella x, jotta lause jäsentyy.
//! - Lause, jota sqlparser ei jäsennä, ilmoitetaan, eikä siitä synny kaaria.
//! - Kohde rajataan KOHDE.json-tiedostossa: juurifunktio, funktiot ja niiden mahdollinen rajaus sekä taulut.
//!   Funktio nimetään moduulin kanssa, esimerkiksi `lahteet::lue`, jossa moduuli on tiedoston nimi ilman päätettä.
//!   Pelkkä nimi kelpaa vain, jos se on yksiselitteinen; muuten ajo pysähtyy. Kaavion solmu on funktion nimi ilman
//!   moduulia. Rajaus on null, koko funktio, tai kaksi merkkijonoa: rajaus alkaa ensimmäiseltä funktion riviltä, jolla
//!   on ensimmäinen merkkijono, ja päättyy ensimmäiseen sitä seuraavaan riviin, jolla on toinen. Rivinumerot
//!   [alku, loppu] toimivat yhä, mutta ne siirtyvät jokaisessa muokkauksessa.
//! - Kutsu yhdistetään kohteen funktioon nimen ja moduulin mukaan: `crate::aanestys::luo_taulut` vain moduulin
//!   aanestys funktioon ja pelkkä `luo_delta` vain saman tiedoston funktioon.
use proc_macro2::Span;
use serde_json::Value;
use sqlparser::ast::{visit_relations, ObjectName, Spanned, Statement};
use sqlparser::dialect::DuckDbDialect;
use sqlparser::parser::Parser;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::ControlFlow;
use std::path::Path;
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Expr, Lit, Token};

/// Funktion rungon tapahtuma lähdekoodin järjestyksessä.
#[derive(Debug, Clone)]
enum Tapahtuma {
    /// SQL-merkkijono (pohja, alkurivi).
    Sql(String),
    /// `let nimi = format!("pohja")`.
    Let(String, String),
    /// Kutsu kohteen funktioon (nimi, merkkijonoargumentit paikoittain).
    Kutsu(String, Vec<Option<String>>),
    /// `appender("taulu")`.
    Appender(String),
}

/// Kohteen funktion rajaus KOHDE.json-tiedostosta.
#[derive(Clone)]
enum Rajaus {
    Koko,
    Rivit(usize, usize),
    Merkit(String, String),
}

struct Funktio {
    tiedosto: String,
    /// Ratkaistu rivirajaus, None on koko funktio.
    raja: Option<(usize, usize)>,
    alku: usize,
    parametrit: Vec<String>,
    tapahtumat: Vec<(usize, usize, Tapahtuma)>,
}

const SQL_ALUT: [&str; 7] = ["CREATE", "INSERT", "DELETE", "DROP", "SELECT", "WITH", "BEGIN"];

fn rivi(s: Span) -> (usize, usize) {
    let p = s.start();
    (p.line, p.column)
}

fn on_sql(s: &str) -> bool {
    let t = s.trim_start().to_uppercase();
    SQL_ALUT.iter().any(|k| t.starts_with(k))
}

fn merkkijono(e: &Expr) -> Option<String> {
    match e {
        Expr::Lit(l) => match &l.lit {
            Lit::Str(s) => Some(s.value()),
            _ => None,
        },
        Expr::Reference(r) => merkkijono(&r.expr),
        Expr::Array(a) => a.elems.first().and_then(merkkijono),
        _ => None,
    }
}

/// format!-makron ensimmäinen argumentti.
fn format_pohja(m: &syn::Macro) -> Option<(String, Span)> {
    if !m.path.is_ident("format") {
        return None;
    }
    let argit = m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated).ok()?;
    match argit.first()? {
        Expr::Lit(syn::ExprLit { lit: Lit::Str(s), .. }) => Some((s.value(), s.span())),
        _ => None,
    }
}

struct Keraaja<'a> {
    kohteet: &'a HashMap<String, Option<String>>,
    moduuli: String,
    tapahtumat: Vec<(usize, usize, Tapahtuma)>,
}

impl<'a> Keraaja<'a> {
    fn lisaa(&mut self, span: Span, t: Tapahtuma) {
        let (r, c) = rivi(span);
        self.tapahtumat.push((r, c, t));
    }
}

impl<'a, 'ast> Visit<'ast> for Keraaja<'a> {
    fn visit_local(&mut self, l: &'ast syn::Local) {
        if let (syn::Pat::Ident(p), Some(init)) = (&l.pat, &l.init) {
            if let Expr::Macro(m) = &*init.expr {
                if let Some((pohja, span)) = format_pohja(&m.mac) {
                    if !on_sql(&pohja) {
                        self.lisaa(span, Tapahtuma::Let(p.ident.to_string(), pohja));
                        return;
                    }
                }
            }
        }
        syn::visit::visit_local(self, l);
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        if let Some((pohja, span)) = format_pohja(m) {
            if on_sql(&pohja) {
                self.lisaa(span, Tapahtuma::Sql(pohja));
            }
        }
    }

    fn visit_lit_str(&mut self, s: &'ast syn::LitStr) {
        if on_sql(&s.value()) {
            self.lisaa(s.span(), Tapahtuma::Sql(s.value()));
        }
    }

    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        if let Expr::Path(p) = &*c.func {
            if let Some(nimi) = p.path.segments.last().map(|s| s.ident.to_string()) {
                let osat: Vec<String> = p.path.segments.iter().map(|s| s.ident.to_string()).collect();
                // Polun moduuli: edellinen osa, tai sama tiedosto, kun polku on pelkkä nimi tai self::nimi.
                let polun_moduuli = match osat.len() {
                    1 => Some(self.moduuli.clone()),
                    n => match osat[n - 2].as_str() {
                        "self" => Some(self.moduuli.clone()),
                        "crate" | "super" => None,
                        m => Some(m.to_string()),
                    },
                };
                let sama = match (self.kohteet.get(&nimi), &polun_moduuli) {
                    (Some(Some(m)), Some(pm)) => m == pm,
                    (Some(_), _) => true,
                    (None, _) => false,
                };
                if sama {
                    let argit = c.args.iter().map(merkkijono).collect();
                    let span = p.path.segments.last().unwrap().ident.span();
                    self.lisaa(span, Tapahtuma::Kutsu(nimi, argit));
                }
            }
        }
        syn::visit::visit_expr_call(self, c);
    }

    fn visit_expr_method_call(&mut self, c: &'ast syn::ExprMethodCall) {
        if c.method == "appender" {
            if let Some(t) = c.args.first().and_then(merkkijono) {
                self.lisaa(c.method.span(), Tapahtuma::Appender(t));
            }
        }
        syn::visit::visit_expr_method_call(self, c);
    }
}

fn lopeta(viesti: String) -> ! {
    eprintln!("{viesti}");
    std::process::exit(2);
}

/// Lukee kohteen funktiot. kohteet: nimi -> moduuli, rajaukset: nimi -> rajaus.
fn lue_funktiot(src: &Path, kohteet: &HashMap<String, Option<String>>, rajaukset: &HashMap<String, Rajaus>) -> HashMap<String, Funktio> {
    let mut tulos: HashMap<String, Funktio> = HashMap::new();
    let mut tiedostot: Vec<_> = std::fs::read_dir(src).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rs")).collect();
    tiedostot.sort();
    for f in tiedostot {
        let teksti = std::fs::read_to_string(&f).unwrap();
        let moduuli = f.file_stem().unwrap().to_string_lossy().to_string();
        let rivit: Vec<&str> = teksti.lines().collect();
        let ast = syn::parse_file(&teksti).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for item in ast.items {
            let syn::Item::Fn(func) = item else { continue };
            let nimi = func.sig.ident.to_string();
            match kohteet.get(&nimi) {
                None => continue,
                Some(Some(m)) if *m != moduuli => continue,
                _ => {}
            }
            if let Some(aiempi) = tulos.get(&nimi) {
                lopeta(format!("funktio {nimi} on sekä tiedostossa {} että {}: nimeä moduuli kohteessa, esimerkiksi {}::{nimi}",
                    aiempi.tiedosto, f.file_name().unwrap().to_string_lossy(), moduuli));
            }
            let alku = rivi(func.sig.ident.span()).0;
            let loppu = rivi(func.block.brace_token.span.close()).0;
            let raja = match &rajaukset[&nimi] {
                Rajaus::Koko => None,
                Rajaus::Rivit(a, b) => Some((*a, *b)),
                Rajaus::Merkit(x, y) => {
                    let etsi = |mista: usize, m: &str| (mista..=loppu).find(|r| rivit[r - 1].contains(m));
                    let a = etsi(alku, x).unwrap_or_else(|| lopeta(format!("{moduuli}::{nimi}: rajauksen alkua {x:?} ei löytynyt")));
                    let b = etsi(a, y).unwrap_or_else(|| lopeta(format!("{moduuli}::{nimi}: rajauksen loppua {y:?} ei löytynyt riviltä {a} alkaen")));
                    Some((a, b))
                }
            };
            let parametrit = func.sig.inputs.iter().filter_map(|a| match a {
                syn::FnArg::Typed(t) => match &*t.pat {
                    syn::Pat::Ident(i) => Some(i.ident.to_string()),
                    _ => None,
                },
                _ => None,
            }).collect();
            let mut k = Keraaja { kohteet, moduuli: moduuli.clone(), tapahtumat: vec![] };
            k.visit_block(&func.block);
            k.tapahtumat.sort_by_key(|(r, c, _)| (*r, *c));
            tulos.insert(nimi, Funktio {
                tiedosto: f.file_name().unwrap().to_string_lossy().into(),
                raja,
                alku,
                parametrit,
                tapahtumat: k.tapahtumat,
            });
        }
    }
    tulos
}

/// Korvaa {nimi}-parametrit ympäristöstä. Ratkaisemattomat ja {}-paikat korvataan tunnisteella x.
fn korvaa(pohja: &str, ymp: &HashMap<String, String>) -> String {
    let mut s = pohja.to_string();
    for _ in 0..3 {
        let mut ulos = String::new();
        let mut loput = s.as_str();
        while let Some(i) = loput.find('{') {
            ulos.push_str(&loput[..i]);
            match loput[i..].find('}') {
                Some(j) => {
                    let nimi = &loput[i + 1..i + j];
                    if nimi.chars().all(|c| c.is_alphanumeric() || c == '_') {
                        ulos.push_str(ymp.get(nimi).map(String::as_str).unwrap_or("x"));
                    } else {
                        ulos.push_str(&loput[i..=i + j]);
                    }
                    loput = &loput[i + j + 1..];
                }
                None => {
                    ulos.push_str(&loput[i..]);
                    loput = "";
                }
            }
        }
        ulos.push_str(loput);
        s = ulos;
    }
    s.replace("{{", "{").replace("}}", "}")
}

fn nimi(o: &ObjectName) -> String {
    o.to_string().rsplit('.').next().unwrap().trim_matches('"').to_string()
}

/// Lauseen kirjoitukset ja luvut: (laji, taulu).
/// Rivit ovat sqlparserin sijainteja merkkijonon sisällä, 1-pohjaisia.
fn luokittele(st: &Statement) -> (Vec<(&'static str, String, u64)>, Vec<(String, u64)>) {
    let mut kirj: Vec<(&'static str, String, u64)> = vec![];
    let l = st.span().start.line;
    match st {
        Statement::CreateTable(c) => kirj.push(("CREATE", nimi(&c.name), l)),
        Statement::Insert(i) => kirj.push(("INSERT", i.table.to_string().rsplit('.').next().unwrap().trim_matches('"').to_string(), l)),
        Statement::Delete(d) => {
            let taulut = match &d.from {
                sqlparser::ast::FromTable::WithFromKeyword(t) | sqlparser::ast::FromTable::WithoutKeyword(t) => t,
            };
            for t in taulut {
                if let sqlparser::ast::TableFactor::Table { name, .. } = &t.relation {
                    kirj.push(("DELETE", nimi(name), l));
                }
            }
        }
        Statement::Drop { names, .. } => names.iter().for_each(|n| kirj.push(("DROP", nimi(n), n.span().start.line))),
        _ => {}
    }
    let kohteet: HashSet<String> = kirj.iter().map(|(_, t, _)| t.clone()).collect();
    let mut luvut: Vec<(String, u64)> = vec![];
    let _ = visit_relations(st, |r| {
        let t = nimi(r);
        if !kohteet.contains(&t) && !luvut.iter().any(|(x, _)| *x == t) {
            luvut.push((t, r.span().start.line));
        }
        ControlFlow::<()>::Continue(())
    });
    (kirj, luvut)
}

struct Ajo<'a> {
    fns: &'a HashMap<String, Funktio>,
    taulut: &'a HashSet<String>,
    tapahtumat: Vec<(String, String, String, String)>,
    jasentamatta: Vec<String>,
}

impl<'a> Ajo<'a> {
    fn kulje(&mut self, nimi_: &str, mut ymp: HashMap<String, String>, pino: &mut Vec<String>) {
        let f = &self.fns[nimi_];
        let raja = f.raja;
        for (r, _, t) in &f.tapahtumat {
            if raja.is_some_and(|(a, b)| *r < a || *r > b) {
                continue;
            }
            let paikka = format!("{}:{}", f.tiedosto, r);
            match t {
                Tapahtuma::Let(n, pohja) => {
                    let v = korvaa(pohja, &ymp);
                    ymp.insert(n.clone(), v);
                }
                Tapahtuma::Appender(taulu) => {
                    if self.taulut.contains(taulu) {
                        self.tapahtumat.push((nimi_.into(), taulu.clone(), "APPEND".into(), paikka));
                    }
                }
                Tapahtuma::Kutsu(kutsuttu, argit) => {
                    if kutsuttu == nimi_ || pino.contains(kutsuttu) {
                        continue;
                    }
                    let k = &self.fns[kutsuttu];
                    let uusi = k.parametrit.iter().zip(argit).filter_map(|(p, a)| a.clone().map(|a| (p.clone(), a))).collect();
                    self.tapahtumat.push((nimi_.into(), kutsuttu.clone(), "kutsuu".into(), paikka));
                    pino.push(nimi_.into());
                    self.kulje(kutsuttu, uusi, pino);
                    pino.pop();
                }
                Tapahtuma::Sql(pohja) => {
                    let sql = korvaa(pohja, &ymp);
                    let lauseet = match Parser::parse_sql(&DuckDbDialect {}, &sql) {
                        Ok(l) => l,
                        Err(e) => {
                            self.jasentamatta.push(format!("{paikka}: {e}"));
                            continue;
                        }
                    };
                    for st in &lauseet {
                        // Lähderivi on merkkijonon alkurivi + sqlparserin rivi merkkijonossa - 1.
                        let lahde = |l: u64| format!("{}:{}", f.tiedosto, r + (l.max(1) as usize) - 1);
                        let lpaikka = lahde(st.span().start.line);
                        let (kirj, luvut) = luokittele(st);
                        for (laji, taulu, l) in kirj {
                            if self.taulut.contains(&taulu) {
                                let p = if l > 0 { lahde(l) } else { lpaikka.clone() };
                                self.tapahtumat.push((nimi_.into(), taulu, laji.into(), p));
                            }
                        }
                        for (taulu, l) in luvut {
                            if self.taulut.contains(&taulu) {
                                self.tapahtumat.push((taulu, nimi_.into(), "SELECT".into(), lahde(l)));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Suunnitelman kaaret: (lähtö, kohde) -> (järjestysnumero, selitteen loppu).
/// Suunnitelman DOT-teksti tiedostosta tai speksin osiosta.
fn suunnitelman_teksti(polku: &Path, osio: Option<&str>) -> String {
    let teksti = std::fs::read_to_string(polku).unwrap_or_else(|e| lopeta(format!("{}: {e}", polku.display())));
    if polku.extension().is_none_or(|e| e != "md") {
        return teksti;
    }
    let osio = osio.unwrap_or_else(|| lopeta("suunnitelma on Markdown-tiedosto, mutta kohteesta puuttuu kenttä suunnitelma_osio".into()));
    let rivit: Vec<&str> = teksti.lines().collect();
    let otsikko = rivit.iter().position(|r| r.starts_with('#') && r.trim_start_matches('#').trim() == osio)
        .unwrap_or_else(|| lopeta(format!("{}: otsikkoa {osio:?} ei löytynyt", polku.display())));
    let alku = (otsikko + 1..rivit.len()).find(|&i| rivit[i].trim() == "```dot")
        .unwrap_or_else(|| lopeta(format!("{}: osiosta {osio:?} ei löytynyt ```dot-lohkoa", polku.display())));
    let loppu = (alku + 1..rivit.len()).find(|&i| rivit[i].trim() == "```")
        .unwrap_or_else(|| lopeta(format!("{}: osion {osio:?} dot-lohko ei pääty", polku.display())));
    rivit[alku + 1..loppu].join("\n") + "\n"
}

fn lue_kasin(teksti: &str) -> BTreeMap<(String, String), (usize, String)> {
    let mut kaaret = BTreeMap::new();
    for rivi in teksti.lines() {
        let Some((vasen, oikea)) = rivi.split_once("->") else { continue };
        let a = vasen.trim().to_string();
        let b: String = oikea.trim().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let Some(i) = rivi.find("label=\"") else { continue };
        let loppu = &rivi[i + 7..];
        let n: String = loppu.chars().take_while(char::is_ascii_digit).collect();
        let teksti = loppu[n.len()..].split('"').next().unwrap_or("").trim().to_string();
        if let Ok(n) = n.parse() {
            kaaret.entry((a, b)).or_insert((n, teksti));
        }
    }
    kaaret
}

// Sujuvuusvilkun värit ja muodot, app/style.css ja app/map.ts: tumma neutraali pohja, harmaasävyt ja väri vain
// merkitykselle. Kaaren laji erotetaan viivatyylillä kuten kulkutavat kartassa: kutsu yhtenäinen, kirjoitus
// katkoviiva, luku pisteviiva. Punainen #e5484d on varattu suunnitelman ja toteutuksen erolle.
const POHJA: &str = "#0a0a0a";
const TEKSTI: &str = "#f2f2f2";
const HIMMEA: &str = "#a0a0a0";
const VIIVA: &str = "#3a3a3a";
const ERO: &str = "#e5484d";

fn html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Kaaren selite: järjestysnumero, laji ja riviviite tasalevyisenä.
fn seloste(n: usize, rivit: &[String], vari: &str) -> String {
    let osat: Vec<String> = rivit.iter().map(|r| match r.rsplit_once(' ') {
        Some((laji, paikka)) => format!("{} <FONT FACE=\"Menlo\">{}</FONT>", html(laji), html(paikka)),
        None => html(r),
    }).collect();
    format!("<<FONT COLOR=\"{vari}\">{n} {}</FONT>>", osat.join("<BR ALIGN=\"LEFT\"/>"))
}

fn viivatyyli(laji: &str) -> &'static str {
    match laji {
        "kutsuu" => "solid",
        "SELECT" => "dotted",
        _ => "dashed",
    }
}

/// FNV-1a 64 -tiiviste suunnitelman DOT-tekstistä.
fn tiiviste(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

const KUVAN_MERKKI: &str = "<!-- generoi-dot suunnitelma ";

/// Piirtää suunnitelman SVG-kuvaksi ja kirjoittaa siihen DOT-lohkon tiivisteen.
fn piirra_kuva(kohde: &Value, speksi: &Path) {
    let kuva = kohde["suunnitelma_kuva"].as_str().unwrap_or_else(|| lopeta("kohteesta puuttuu kenttä suunnitelma_kuva".into()));
    let dot = suunnitelman_teksti(speksi, kohde["suunnitelma_osio"].as_str());
    let mut prosessi = std::process::Command::new("dot").arg("-Tsvg")
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn()
        .unwrap_or_else(|e| lopeta(format!("Graphvizin dot-ohjelmaa ei voitu ajaa: {e}")));
    use std::io::Write;
    prosessi.stdin.take().unwrap().write_all(dot.as_bytes()).unwrap();
    let tulos = prosessi.wait_with_output().unwrap();
    if !tulos.status.success() {
        lopeta(format!("dot epäonnistui: {}", String::from_utf8_lossy(&tulos.stderr)));
    }
    let svg = String::from_utf8(tulos.stdout).unwrap();
    let alku = svg.find("<svg").unwrap_or_else(|| lopeta("dot ei tuottanut SVG:tä".into()));
    let sisalto = format!("{}{KUVAN_MERKKI}{} -->\n{}", &svg[..alku], tiiviste(&dot), &svg[alku..]);
    std::fs::write(kuva, sisalto).unwrap_or_else(|e| lopeta(format!("{kuva}: {e}")));
    println!("{kuva} piirretty, tiiviste {}", tiiviste(&dot));
}

/// Pysäyttää ajon, jos speksin kuva ei vastaa speksin DOT-lohkoa.
fn tarkista_kuva(kohde: &Value, dot: &str) {
    let Some(kuva) = kohde["suunnitelma_kuva"].as_str() else { return };
    let svg = std::fs::read_to_string(kuva).unwrap_or_else(|e| lopeta(format!("{kuva}: {e}; piirrä se: generoi-dot kuva KOHDE.json SPEKSI.md")));
    let kuvan = svg.split(KUVAN_MERKKI).nth(1).and_then(|s| s.split(' ').next()).unwrap_or("");
    if kuvan != tiiviste(dot) {
        lopeta(format!("{kuva} on vanha: se ei vastaa speksin suunnitelmaa; piirrä se uudelleen: generoi-dot kuva KOHDE.json SPEKSI.md"));
    }
}

fn main() {
    let argit: Vec<String> = std::env::args().collect();
    if argit.len() == 4 && argit[1] == "kuva" {
        let kohde: Value = serde_json::from_str(&std::fs::read_to_string(&argit[2]).unwrap()).unwrap();
        piirra_kuva(&kohde, Path::new(&argit[3]));
        return;
    }
    if argit.len() != 5 && argit.len() != 6 {
        eprintln!("käyttö: generoi-dot SRC KOHDE.json SUUNNITELMA.dot GENEROITU.dot [RELEASE]\n       generoi-dot kuva KOHDE.json SPEKSI.md");
        std::process::exit(2);
    }
    let kohde: Value = serde_json::from_str(&std::fs::read_to_string(&argit[2]).unwrap()).unwrap();
    // Kohteen avain on moduuli::nimi tai nimi. Kaavion solmu on nimi.
    let jaa = |k: &str| match k.rsplit_once("::") {
        Some((m, n)) => (n.to_string(), Some(m.to_string())),
        None => (k.to_string(), None),
    };
    let juuri = jaa(kohde["juuri"].as_str().unwrap()).0;
    let mut jarjestys: Vec<String> = vec![];
    // Solmun nimi kaaviossa: moduuli::nimi, kun kohde nimeää moduulin, kuten suunnitelmassa.
    let mut nayttonimi: HashMap<String, String> = HashMap::new();
    let mut kohteet: HashMap<String, Option<String>> = HashMap::new();
    let mut rajaukset: HashMap<String, Rajaus> = HashMap::new();
    for (k, v) in kohde["funktiot"].as_object().unwrap() {
        let (n, m) = jaa(k);
        if kohteet.insert(n.clone(), m).is_some() {
            lopeta(format!("kohteessa on kaksi funktiota nimellä {n}"));
        }
        let r = match v.as_array().map(|a| (&a[0], &a[1])) {
            None => Rajaus::Koko,
            Some((Value::String(a), Value::String(b))) => Rajaus::Merkit(a.clone(), b.clone()),
            Some((a, b)) => Rajaus::Rivit(a.as_u64().unwrap() as usize, b.as_u64().unwrap() as usize),
        };
        rajaukset.insert(n.clone(), r);
        nayttonimi.insert(n.clone(), k.clone());
        jarjestys.push(n);
    }
    let taulut_j: Vec<String> = kohde["taulut"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    let taulut: HashSet<String> = taulut_j.iter().cloned().collect();
    // Taulun ryhmän väri, Okabe–Ito-paletti kuten Sujuvuusvilkun raakadataryhmissä. Toisiinsa liittyvät tekstit,
    // eli taulun nimi ja sen kaarten selitteet, piirretään samalla värillä. Viivat ja kuvakkeet ovat harmaita.
    let mut ryhma_vari: HashMap<String, String> = HashMap::new();
    if let Some(r) = kohde["ryhmat"].as_object() {
        for (_, v) in r {
            let vari = v["vari"].as_str().unwrap().to_string();
            for t in v["taulut"].as_array().unwrap() {
                ryhma_vari.insert(t.as_str().unwrap().to_string(), vari.clone());
            }
        }
    }
    let vari_kaarelle = |a: &str, b: &str| -> String {
        ryhma_vari.get(a).or_else(|| ryhma_vari.get(b)).cloned().unwrap_or_else(|| HIMMEA.to_string())
    };

    let fns = lue_funktiot(Path::new(&argit[1]), &kohteet, &rajaukset);
    for k in kohteet.keys() {
        if !fns.contains_key(k) {
            eprintln!("funktiota {k} ei löytynyt");
            std::process::exit(2);
        }
    }
    let mut ajo = Ajo { fns: &fns, taulut: &taulut, tapahtumat: vec![], jasentamatta: vec![] };
    ajo.kulje(&juuri, HashMap::new(), &mut vec![]);
    // Nolla tapahtumaa on kohteen tai työkalun virhe eikä suunnitelman ja toteutuksen ero.
    if ajo.tapahtumat.is_empty() {
        lopeta(format!("kohteesta {} ei löytynyt yhtään tapahtumaa: tarkista juuri, funktioiden moduulit ja rajaukset", argit[2]));
    }
    // Kaaret numeroidaan ensimmäisen tapahtumansa järjestyksessä 1, 2, 3 ..., kuten suunnitelmassa.
    let mut gen: Vec<((String, String), usize, Vec<String>)> = vec![];
    for (a, b, laji, paikka) in ajo.tapahtumat.iter() {
        let avain = (a.clone(), b.clone());
        match gen.iter_mut().find(|(k, _, _)| *k == avain) {
            Some((_, _, l)) => l.push(format!("{laji} {paikka}")),
            None => gen.push((avain, gen.len() + 1, vec![format!("{laji} {paikka}")])),
        }
    }

    let suunnitelma = suunnitelman_teksti(Path::new(&argit[3]), kohde["suunnitelma_osio"].as_str());
    tarkista_kuva(&kohde, &suunnitelma);
    let kasin = lue_kasin(&suunnitelma);
    if kasin.is_empty() {
        lopeta(format!("suunnitelmasta {} ei löytynyt yhtään kaarta", argit[3]));
    }
    let mut dot = vec![
        "// Generoitu: generoi-dot (Rust, syn ja sqlparser). Älä muokkaa käsin.".to_string(),
        format!("// Release: {}", argit.get(5).map(String::as_str).unwrap_or("ei annettu")),
        format!("// Lähde: {}, kohde: {}", argit[1], argit[2]),
        "digraph generoitu {".into(),
        format!("  rankdir=LR; bgcolor=\"{POHJA}\"; fontname=\"Helvetica\"; fontcolor=\"{HIMMEA}\"; pad=0.3;"),
        format!("  node [fontname=\"Helvetica\", fontsize=11, color=\"{HIMMEA}\", fontcolor=\"{TEKSTI}\"];"),
        format!("  edge [fontname=\"Helvetica\", fontsize=9, color=\"{HIMMEA}\", arrowsize=0.7];"),
        format!("  subgraph cluster_rust {{ label=\"Rust-funktiot\"; style=rounded; color=\"{VIIVA}\"; node [shape=box, style=rounded];"),
    ];
    for f in &jarjestys {
        dot.push(format!("    {f} [label=<{}<BR/><FONT FACE=\"Menlo\" POINT-SIZE=\"9\" COLOR=\"{HIMMEA}\">{}:{}</FONT>>];", html(&nayttonimi[f]), fns[f].tiedosto, fns[f].alku));
    }
    dot.push("  }".into());
    dot.push(format!("  subgraph cluster_db {{ label=\"DuckDB-taulut\"; style=rounded; color=\"{VIIVA}\"; node [shape=cylinder];"));
    for t in &taulut_j {
        let v = ryhma_vari.get(t).map(String::as_str).unwrap_or(HIMMEA);
        dot.push(format!("    {t} [fontcolor=\"{v}\"];"));
    }
    dot.push("  }".into());
    for ((a, b), n, lajit) in &gen {
        let laji = lajit[0].split(' ').next().unwrap();
        // Kaari, jota suunnitelmassa ei ole, piirretään punaisella.
        let vari = if kasin.contains_key(&(a.clone(), b.clone())) { vari_kaarelle(a, b) } else { ERO.to_string() };
        // Ryhmän väri vain tekstiin. Viiva on harmaa, paitsi erossa punainen.
        let (viiva, paksuus) = if vari == ERO { (ERO, "1.6") } else { (HIMMEA, "1.0") };
        dot.push(format!("  {a} -> {b} [label={}, color=\"{viiva}\", penwidth={paksuus}, style={}];", seloste(*n, lajit, &vari), viivatyyli(laji)));
    }
    // Suunniteltu kaari, joka ei toteutunut, piirretään punaisella ja ohuena suunnitelman numerolla.
    for ((a, b), (n, teksti)) in &kasin {
        if gen.iter().any(|(k, _, _)| k.0 == *a && k.1 == *b) {
            continue;
        }
        let laji = if teksti.contains("kutsuu") { "kutsuu" } else if taulut.contains(a) { "SELECT" } else { "kirjoitus" };
        let rivit = vec![format!("ei toteutunut: {teksti}")];
        dot.push(format!("  {a} -> {b} [label={}, color=\"{ERO}\", style={}, penwidth=0.6];", seloste(*n, &rivit, ERO), viivatyyli(laji)));
    }
    dot.push("}".into());
    std::fs::write(&argit[4], dot.join("\n") + "\n").unwrap();

    let gen_map: HashMap<_, _> = gen.iter().map(|(k, n, l)| (k.clone(), (*n, l.clone()))).collect();
    println!("Toteutus: {} kaarta, {} tapahtumaa. Suunnitelma: {} kaarta.", gen.len(), ajo.tapahtumat.len(), kasin.len());
    if !ajo.jasentamatta.is_empty() {
        println!("\nSQL, jota sqlparser ei jäsentänyt ({}):", ajo.jasentamatta.len());
        ajo.jasentamatta.iter().for_each(|j| println!("  {j}"));
    }
    let vain_koodi: Vec<_> = gen.iter().filter(|(k, _, _)| !kasin.contains_key(k)).collect();
    println!("\nToteutui ilman suunnitelmaa ({}):", vain_koodi.len());
    for ((a, b), _, l) in &vain_koodi {
        println!("  {a} -> {b}: {}", l.join(", "));
    }
    let vain_kasin: Vec<_> = kasin.iter().filter(|(k, _)| !gen_map.contains_key(*k)).collect();
    println!("\nSuunniteltu, ei toteutunut ({}):", vain_kasin.len());
    for ((a, b), (n, t)) in &vain_kasin {
        println!("  {a} -> {b}: {n} {t}");
    }
    let yhteiset: Vec<_> = gen.iter().filter(|(k, _, _)| kasin.contains_key(k)).collect();
    let mut ristiin = vec![];
    for (i, x) in yhteiset.iter().enumerate() {
        for y in &yhteiset[i + 1..] {
            if kasin[&x.0].0 > kasin[&y.0].0 {
                ristiin.push((x, y));
            }
        }
    }
    println!("\nJärjestys eri ({} paria, suunnitelmassa myöhemmin mutta toteutuksessa aiemmin):", ristiin.len());
    for (x, y) in &ristiin {
        println!("  {}->{} (suunnitelma {}, toteutus {}) ennen {}->{} (suunnitelma {}, toteutus {})", x.0 .0, x.0 .1, kasin[&x.0].0, x.1, y.0 .0, y.0 .1, kasin[&y.0].0, y.1);
    }
    let virhe = !vain_koodi.is_empty() || !vain_kasin.is_empty() || !ristiin.is_empty() || !ajo.jasentamatta.is_empty();
    std::process::exit(virhe as i32);
}
