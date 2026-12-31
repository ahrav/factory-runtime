use super::*;
use super::words::{spoken, three};

const UR: [&str;2]=["--urgent","probe"];
const A:&str="KIT-STORE-HARM-A";
const B:&str="KIT-STORE-HARM-B";
const C:&str="KIT-STORE-HARM-C";
fn busy(w:&Whole) {let mark=w.host.path("quiet");w.test("ready",&format!("test -e {mark} || {{ echo busy; exit 1; }}")); fs::write(mark,"").unwrap();}
fn set(w:&Whole,b:bool){let p=w.host.dir.join("quiet");if b {let _=fs::remove_file(p);}else {fs::write(p,"").unwrap();}}
fn word(w:&Whole,file:&str,n:u64,ago:u64){w.say(file,&format!("back: camp {n}\n"),ago);}
fn del(w:&Whole,name:&str){let _=fs::remove_file(w.host.dir.join("said/whole").join(name));}
fn passes(w:&Whole,n:u32){for _ in 0..n{w.host.pass();}}
fn state(w:&Whole)->Value{json_at(&w.host.dir.join("store/state.json"))}
fn row(w:&Whole,p:&str)->Value {state(w)[p]["whole/camp"].clone()}
fn gen(w:&Whole)->Value{json_at(&w.host.dir.join("store/store/whole.camp/publication-camp.json"))["distributed"]["generation"].clone()}
fn trial(w:&Whole,n:u64)->Value{state(w)["trials"].as_object().unwrap().values().find(|v|v["release"]==n).cloned().unwrap_or(Value::Null)}
fn ts(w:&Whole,n:u64)->String{let t=trial(w,n);format!("{}:{}:{}",t["verdict"],t["why"],t["since"])}
fn stat(w:&Whole)->String{format!("runs={} b={} pub={} recall={} by={} off={} left={} ran={}",w.read("a"),w.read("b"),gen(w),row(w,"recalls")["to"]["generation"],row(w,"by"),row(w,"off")["number"],row(w,"left"),row(w,"ran"))}
const USED:&str="if awk -v s=\"$SINCE\" -v r=\"$((GENERATION / 1000))\" '$1 >= s && $2 == r && $3 == \"bad\" {exit 1}' jobs; then awk -v s=\"$SINCE\" -v r=\"$((GENERATION / 1000))\" '$1 >= s && $2 == r && $3 == \"ok\" {i++} END {print 0+i}' jobs; else echo failed-job-on-$GENERATION; exit 1; fi";
fn job(w:&Whole,n:u64,result:&str){let now=Command::new("date").args(["-u","+%FT%T.%3NZ"]).output().unwrap();let mut log=fs::read_to_string(w.at("jobs")).unwrap();log+=&format!("{} {n} {result}\n", text(&now.stdout));fs::write(w.at("jobs"),log).unwrap();}
fn start()->Whole {let w=spoken();w.publish(&["sign","camp"]);fs::write(w.at("jobs"),"").unwrap();w.test("used",USED);busy(&w);w}

#[test]
fn second_11_new_release_and_running_job(){for early in [false,true]{for stop in [false,true]{let w=start();for n in ["2","3"] {w.whole_of(n,&[]);passes(&w,1);} for _ in 0..if early{5}else{1} {job(&w,3,"ok");}passes(&w,1);set(&w,true);word(&w,A,2,60);passes(&w,1);job(&w,3,"bad");w.whole_of("4",&[]);passes(&w,1);del(&w,A);set(&w,false);passes(&w,2);println!("CASE11 early={early} stop={stop} after withdrawal: {} t3={} t4={}", stat(&w),ts(&w,3),ts(&w,4));if stop {w.publish(&["stop","camp","4","bad four"]);passes(&w,3);for _ in 0..6{job(&w,3,"ok");}passes(&w,2);}println!("CASE11 early={early} stop={stop} final {} t3={} advance={}",stat(&w),ts(&w,3),w.publish(&["advance"]).replace('\n'," | "));}}}

#[test]
fn second_12_three_words(){for order in [[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]]{let w=three();busy(&w);set(&w,true);for (i,(f,n)) in [(A,1),(B,2),(C,1)].iter().enumerate(){word(&w,f,*n,60-i as u64*10);passes(&w,1);}for i in order {del(&w,[A,B,C][i]);passes(&w,1);println!("CASE12 {order:?} removed {i}: {}",stat(&w));}set(&w,false);passes(&w,3);println!("CASE12 {order:?} settled {}",stat(&w));}}

#[test]
fn second_13_go_back_and_leave(){for leave in [false,true]{for elapsed in [false,true]{let w=three();busy(&w);set(&w,true);word(&w,A,2,60);passes(&w,1);del(&w,A);if elapsed{passes(&w,1);}w.host.top(&["go-back","whole","camp","1","manual"],0);word(&w,B,2,30);passes(&w,1);del(&w,B);if leave{w.host.top(&["leave","whole","camp"],0);w.host.top(&["join",&w.host.path("whole.json")],0);}set(&w,false);passes(&w,4);println!("CASE13 leave={leave} elapsed={elapsed} {}",stat(&w));}}}

#[test]
fn second_14_rollback_lineage(){let w=start();w.host.config(0,0);w.whole_of("2",&[]);passes(&w,1);w.whole_of("3",&[]);w.whole_of("4",&[]);passes(&w,1);fs::write(w.at("b"),"mine").unwrap();w.revise();passes(&w,2);println!("CASE14 start {}",stat(&w));set(&w,true);word(&w,A,3,60);passes(&w,2);println!("CASE14 first {}",stat(&w));word(&w,B,2,30);passes(&w,2);println!("CASE14 second {}",stat(&w));del(&w,A);del(&w,B);passes(&w,2);set(&w,false);passes(&w,2);println!("CASE14 cancel {}",stat(&w));w.publish(&["stop","camp","4","bad four"]);passes(&w,3);println!("CASE14 final {}",stat(&w));}

#[test]
fn second_15_stop_either(){for stop in [2,3]{for before in [true,false]{let w=start();for a in ["2","3"] {w.whole_of(a,&[]);passes(&w,1);}set(&w,true);word(&w,A,2,60);passes(&w,1);del(&w,A);if !before{passes(&w,1);}w.publish(&["stop","camp",&stop.to_string(),"bad release"]);set(&w,false);passes(&w,4);println!("CASE15 before={before} stop={stop} {}",stat(&w));}}}

#[test]
fn second_16_failpoints(){for phase in ["newword","base","note","back","urgent","intent","entered"] {for guarded in [false,true]{let w=three();busy(&w);set(&w,true);word(&w,A,2,60);fs::write(w.host.dir.join(format!("store/cut-{phase}")),"").unwrap();let out=w.host.command().args(["pass",&w.host.path("store")]).output().unwrap();println!("CASE16 {phase} guarded={guarded} firstsignal={:?} {}",out.status.signal(),stat(&w));assert_eq!(out.status.signal(),Some(9));del(&w,A);set(&w,false);passes(&w,3);if guarded {w.say(B,"hold every forward release",30);}w.whole_of("4",&UR);passes(&w,3);println!("CASE16 {phase} guarded={guarded} after4 {}",stat(&w));}}}

#[test]
fn second_17_trial_baseline_on_replaced_word(){for spare in [false,true]{for to in [2,3]{let w=start();w.host.config(0,0);w.whole_of("2",&[]);passes(&w,1);fs::write(w.at("b"),"revised-on-two").unwrap();w.revise();passes(&w,1);w.whole_of("3",&[]);w.whole_of("4",&[]);passes(&w,1);let orig=row(&w,"ran");assert_eq!(w.read("b"),"revised-on-two");fs::write(w.at("b"),"1").unwrap();w.revise();passes(&w,1);set(&w,true);word(&w,A,3,60);passes(&w,2);if !spare{word(&w,B,2,30);passes(&w,2);}del(&w,A);del(&w,B);passes(&w,2);set(&w,false);passes(&w,2);println!("CASE17 spare={spare} to={to} after withdrawal baseline={} orig={} {}",row(&w,"ran")==orig,orig,stat(&w));w.host.top(&["go-back","whole","camp",&to.to_string(),"requested"],0);for i in 1..=4{passes(&w,1);println!("CASE17 spare={spare} to={to} back {i} {}",stat(&w));}}}}

#[test]
fn second_18_harm_with_implicit_target(){for names in [false,true]{let w=start();w.whole_of("2",&[]);w.whole_of("3",&[]);passes(&w,1);set(&w,true);let laterhold=w.say("KIT-STORE-HOLD","",0);let first=if names{"back: camp 1\n"}else{"back: camp\n"};w.say(A,first,60);passes(&w,1);println!("CASE18 named={names} first {}",stat(&w));word(&w,B,2,40);passes(&w,1);fs::remove_file(laterhold).unwrap();set(&w,false);passes(&w,3);println!("CASE18 named={names} quiet {} harms={}",stat(&w),state(&w)["harms"]);}}

#[test]
fn second_19_first_target_already_checked(){let w=three();busy(&w);set(&w,true);word(&w,A,1,60);passes(&w,1);word(&w,B,2,40);passes(&w,1);del(&w,A);set(&w,false);for i in 1..=4{passes(&w,1);println!("CASE19 pass={i} {}",stat(&w));}}

#[test]
fn second_20_actual_check_failure(){let w=start();for a in ["2","3"] {w.whole_of(a,&[]);passes(&w,1);}let root=w.host.dir.join("refuse-checks");let path=w.host.path("refuse-checks");script(&w.host.dir.join("checks-release"), &format!("test ! -f {path} || {{ echo failed-by-check; exit 1; }}"));w.renew(&[("checks",json!({"reads":"checks-release"}))]);passes(&w,1);set(&w,true);word(&w,A,2,60);passes(&w,1);del(&w,A);fs::write(&root,"").unwrap();passes(&w,2);println!("CASE20 after failing checks {} trial={}",stat(&w),ts(&w,3));fs::remove_file(root).unwrap();for _ in 0..6{job(&w,3,"ok");}set(&w,false);passes(&w,2);println!("CASE20 quiet {} trial={} advance={}",stat(&w),ts(&w,3),w.publish(&["advance"]).replace('\n'," | "));}

#[test]
fn second_21_completed_harm_day(){for names in [false,true]{let w=start();w.whole_of("2",&[]);w.whole_of("3",&[]);passes(&w,1);set(&w,true);let f=if names{"back: camp 1\n"}else{"back: camp\n"};w.say(A,f,60);passes(&w,1);word(&w,B,2,40);passes(&w,1);set(&w,false);passes(&w,3);let harms=state(&w)["harms"].clone();println!("CASE21 named={names} ran={} before day={}",w.read("a"),harms);change(&w.host.dir.join("store/state.json"),|s|{for v in s["harms"].as_object_mut().unwrap().values_mut(){v[1]=ago(25*60).into();}});w.whole_of("4",&UR);for i in 1..=4{let said=w.host.pass();println!("CASE21 named={names} past day pass={i} {} {}",stat(&w),said.lines().filter(|l|l.contains("its file")||l.contains("KIT-STORE-HARM-A holds")).collect::<Vec<_>>().join(" | "));}}}

#[test]
fn second_22_passed_suspended_trial(){let w=start();for n in ["2","3"]{w.whole_of(n,&[]);passes(&w,1);}for _ in 0..6{job(&w,3,"ok");}passes(&w,1);w.whole_of("4",&[]);passes(&w,2);println!("CASE22 suspended {} {}",w.read("a"),trial(&w,3));w.publish(&["stop","camp","4","back to 3"]);passes(&w,2);for _ in 0..6{job(&w,3,"ok");}passes(&w,1);println!("CASE22 running {} {}",w.read("a"),trial(&w,3));set(&w,true);word(&w,A,2,60);passes(&w,1);job(&w,3,"bad");w.whole_of("5",&[]);passes(&w,1);del(&w,A);set(&w,false);passes(&w,1);println!("CASE22 withdrawn {} {} advance={}",stat(&w),trial(&w,3),w.publish(&["advance"]).replace('\n'," | "));}

#[test]
fn second_23_reserved_revision(){let w=start();for a in ["2","3"] {w.whole_of(a,&[]);passes(&w,1);}fs::write(w.at("b"),"repair").unwrap();w.revise();passes(&w,1);set(&w,true);word(&w,A,2,60);let store=w.host.dir.join("store/store/whole.camp");let mode=|m:&str|{assert!(Command::new("chmod").arg(m).arg(&store).status().unwrap().success());};mode("a-w");passes(&w,1);mode("u+w");println!("CASE23 failed publication {}",stat(&w));del(&w,A);passes(&w,1);println!("CASE23 cancelled {}",stat(&w));set(&w,false);fs::write(w.at("b"),"repaired-again").unwrap();w.revise();passes(&w,1);println!("CASE23 revised {}",stat(&w));}

#[test]
fn second_24_writer_clock(){for elapsed in [false,true]{let w=three();busy(&w);set(&w,true);word(&w,A,2,60);let f=w.host.dir.join("said/whole").join(A);fs::File::open(&f).unwrap().set_modified(std::time::SystemTime::now()+Duration::from_secs(300)).unwrap();passes(&w,1);w.say("KIT-STORE-FREE","",0);passes(&w,1);println!("CASE24 ahead elapsed={elapsed} {}",stat(&w));if elapsed{del(&w,A);passes(&w,1);word(&w,A,2,0);passes(&w,1);} set(&w,false);passes(&w,3);println!("CASE24 elapsed={elapsed} settled {}",stat(&w));}}

#[test]
fn second_25_write_boundaries(){for cancel in [false,true]{for at in 0..60{let w=three();fs::write(w.at("b"),"mine").unwrap();busy(&w);set(&w,true);word(&w,A,2,60);if cancel{passes(&w,1);del(&w,A);}let out=w.host.command().env("REVIEW_STORE",w.host.path("store")).env("REVIEW_NTH",at.to_string()).args(["pass",&w.host.path("store")]).output().unwrap();let last=text(&out.stderr);let lines:Vec<_>=last.lines().filter(|l|l.starts_with("write#")).collect();if at==0{println!("CASE25 cancel={cancel} writes {}",lines.join("; "));continue;}if out.status.success(){println!("CASE25 cancel={cancel} finished {at}");break;}assert_eq!(out.status.signal(),Some(9));del(&w,A);set(&w,false);passes(&w,3);let initial=w.read("a");w.say(B,"wait for the publisher",5);w.whole_of("4",&UR);passes(&w,3);println!("CASE25 cancel={cancel} {at} after {:?} quiet={initial} with harm={} b={} pub={}",lines.last(),w.read("a"),w.read("b"),gen(&w));}}}

#[test]
fn second_26_revision_behind_harm(){let w=start();for a in ["2","3"] {w.whole_of(a,&[]);passes(&w,1);}fs::write(w.at("b"),"repair").unwrap();let dig=w.revise();passes(&w,1);let store=w.host.dir.join("store/store/whole.camp");let proposed=w.host.dir.join("revision");assert!(Command::new("cp").arg("-a").arg(store.join("releases").join(dig)).arg(&proposed).status().unwrap().success());fs::set_permissions(proposed.join("b"),Permissions::from_mode(0o644)).unwrap();fs::write(proposed.join("b"),"replacement").unwrap();set(&w,true);word(&w,A,2,60);fs::set_permissions(&store,Permissions::from_mode(0o500)).unwrap();passes(&w,1);fs::set_permissions(&store,Permissions::from_mode(0o700)).unwrap();del(&w,A);passes(&w,1);println!("CASE26 called off {}",stat(&w));w.say(B,"hold every forward release",5);set(&w,false);let said=w.host.top(&["revise","whole","camp",proposed.to_str().unwrap()],0);println!("CASE26 revised {} last={}",stat(&w),said.lines().filter(|l|l.contains("has passed")||l.contains("its file")).collect::<Vec<_>>().join(" | "));passes(&w,2);println!("CASE26 guarded result {}",stat(&w));}

#[test]
fn second_27_harm_at_tomorrow(){for named in [false,true]{let w=start();w.whole_of("2",&[]);w.whole_of("3",&[]);passes(&w,1);set(&w,true);w.say(A,if named{"back: camp 1\n"}else{"back: camp\n"},60);passes(&w,1);word(&w,B,2,40);passes(&w,1);set(&w,false);passes(&w,3);w.whole_of("4",&UR);let lib=std::env::var_os("REVIEW_DAY_LIB").unwrap();println!("CASE27 named={named} now {} at={} harms={}",stat(&w),state(&w)["at"],state(&w)["harms"]);for _ in 0..4{let output=w.host.command().env("LD_PRELOAD",&lib).args(["--no-units","--top",&w.host.path("store"),"--host","made-host","pass"]).output().unwrap();assert!(output.status.success(),"{output:?}");}println!("CASE27 named={named} next day {} at={} harms={}",stat(&w),state(&w)["at"],state(&w)["harms"]);}}

#[test]
fn second_28_superseded_before_any_lay(){let w=three();w.test("ready","if [ \"$(cat \"$TREE/a\")\" = 2 ]; then echo never this roll back; exit 1; fi");word(&w,A,2,60);passes(&w,2);println!("CASE28 waiting {}",stat(&w));w.whole_of("4",&UR);w.say("KIT-STORE-REST","rest: camp 4\n",5);passes(&w,3);println!("CASE28 new {}",stat(&w));del(&w,A);let said=w.host.pass();println!("CASE28 gone {} msg={}",stat(&w),said.lines().filter(|l|l.contains("was done")||l.contains("is called off")).collect::<Vec<_>>().join(" | "));w.test("ready",":");w.publish(&["stop","camp","4","bad four"]);passes(&w,4);println!("CASE28 stop {}",stat(&w));}

#[test]
fn second_29_unfinished_implicit_harm(){let w=start();w.whole_of("2",&[]);w.whole_of("3",&[]);passes(&w,1);set(&w,true);w.say(A,"back: camp\n",60);let store=w.host.dir.join("store/store/whole.camp");fs::set_permissions(&store,Permissions::from_mode(0o500)).unwrap();passes(&w,1);fs::set_permissions(&store,Permissions::from_mode(0o700)).unwrap();println!("CASE29 first {}",stat(&w));word(&w,B,2,40);set(&w,false);passes(&w,3);println!("CASE29 second {} harms={}",stat(&w),state(&w)["harms"]);w.whole_of("4",&UR);let lib=std::env::var_os("REVIEW_DAY_LIB").unwrap();for _ in 0..4{let out=w.host.command().env("LD_PRELOAD",&lib).args(["--no-units","--top",&w.host.path("store"),"--host","made-host","pass"]).output().unwrap();assert!(out.status.success(),"{out:?}");}println!("CASE29 past day {} harms={}",stat(&w),state(&w)["harms"]);}

#[test]
fn second_30_repair_behind_two_requests(){let w=start();w.host.config(0,0);w.whole_of("2",&[]);passes(&w,1);fs::write(w.at("b"),"old-value").unwrap();w.revise();passes(&w,1);w.whole_of("3",&[]);w.whole_of("4",&[]);passes(&w,1);assert_eq!(w.read("b"),"old-value");let baseline=row(&w,"ran");fs::write(w.at("b"),"1").unwrap();w.revise();passes(&w,1);set(&w,true);word(&w,A,3,60);let store=w.host.dir.join("store/store/whole.camp");fs::set_permissions(&store,Permissions::from_mode(0o500)).unwrap();passes(&w,1);fs::set_permissions(&store,Permissions::from_mode(0o700)).unwrap();println!("CASE30 first write fails {}",stat(&w));word(&w,B,2,30);passes(&w,1);println!("CASE30 next target {}",stat(&w));del(&w,A);del(&w,B);passes(&w,1);set(&w,false);passes(&w,2);println!("CASE30 after cancellation {} baseline_matches={}",stat(&w),row(&w,"ran")==baseline);w.host.top(&["go-back","whole","camp","2","request two"],0);passes(&w,2);println!("CASE30 back on two {}",stat(&w));}
