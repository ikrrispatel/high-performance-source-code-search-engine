use proptest::prelude::*;
use siftline::{index::build, query::parse, scan::Source, search::retrieve};
proptest! {
#![proptest_config(ProptestConfig::with_cases(128))]
#[test]
fn exhaustive(rows in prop::collection::vec("[αβAabcX0-3 _]{0,200}",1..20),a in "[aAbcαβ]{1,6}",b in "[aAbcαβ]{1,6}"){
let seg=build(rows.iter().enumerate().map(|(i,s)|Source::new(format!("{i:03}"),s.clone())).collect(),1).unwrap();
let pattern=format!("(?:{}|[0-2]+).*{}",a,b);
let re=regex::Regex::new(&pattern).unwrap();
for(q,k)in [(format!("NOT ({a} AND NOT {b})"),0),(format!("{a} OR {b}"),1),(format!("/{pattern}/"),2),(format!("/{a}.*{b}?/"),3),(a.clone(),4)]{
let e=parse(&q,k==4).unwrap();let other=regex::Regex::new(&format!("{a}.*{b}?")).unwrap();
let expected:Vec<_>=rows.iter().enumerate().filter(|(_,t)|match k{
0=>!t.contains(&a)||t.contains(&b),1=>t.contains(&a)||t.contains(&b),2=>re.is_match(t),3=>other.is_match(t),_=>t.to_lowercase().contains(&a.to_lowercase())
}).map(|(i,_)|i).collect();
let actual=retrieve(&seg,&vec![true;rows.len()],&e,&||Ok(())).unwrap().0;
prop_assert_eq!(actual.into_iter().map(|(i,_)|i).collect::<Vec<_>>(),expected);
}
}
}
#[test]
fn limits() {
    for q in [
        "(".repeat(300),
        "a".repeat(2049),
        "NOT ".repeat(65),
        "/a{9999999}/".to_owned(),
    ] {
        assert!(parse(&q, false).is_err())
    }
}
