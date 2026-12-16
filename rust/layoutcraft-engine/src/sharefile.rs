//! The read-only share file (todo T3-12 step 2): ONE self-contained HTML file that people with neither LayoutCraft nor Visio can open in a
//! browser to look at a drawing. Page tabs, pan (drag), zoom (wheel, + and - buttons, Fit), a click on a shape shows its text and shape data, and the
//! comments of the page are listed with their replies. It cannot change the drawing and talks to nothing: no script or style is loaded from
//! anywhere, there is no form, and a content security policy forbids any connection. This is not the "Web page" export (`webpage.rs`, which keeps
//! hyperlinks and is compared with the web shell's output); it adds the viewer.
use serde_json::{json, Value};

use crate::svgutil::is_js_space;
use crate::webpage::prefix_ids;
use crate::Engine;

/// What the file holds, for the message after exporting.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareFile {
    pub html: String,
    pub pages: usize,
    pub shapes_with_data: usize,
    pub comments: usize,
}

const HEAD: &str = r####"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'unsafe-inline'">
<title>"####;

const STYLE: &str = r####"</title>
<style>
html,body{height:100%;margin:0}body{display:flex;flex-direction:column;font:14px system-ui,sans-serif;background:#f3f3f3;color:#1a1a1a}
nav{display:flex;gap:2px;padding:6px 8px 0;background:#e6e6e6;flex-wrap:wrap;align-items:flex-end}
nav button.tab{border:1px solid #767676;border-bottom:0;background:#ddd;padding:5px 12px;cursor:pointer;color:#1a1a1a}
nav button.tab[aria-selected=true]{background:#fff;font-weight:600}
nav .tools{margin-left:auto;display:flex;gap:4px;padding-bottom:4px}
nav .tools button{border:1px solid #767676;background:#fff;padding:3px 10px;cursor:pointer;min-width:2em;color:#1a1a1a}
#body{flex:1;display:flex;min-height:0}
#view{flex:1;overflow:hidden;position:relative;cursor:grab;background:#fff;touch-action:none}
#view.drag{cursor:grabbing}
#stage{transform-origin:0 0;position:absolute;left:0;top:0}
#stage svg{display:block;background:#fff}
#stage svg g[data-vid]{cursor:pointer}
#stage svg g.picked{outline:2px solid #0b57d0}
aside{width:300px;max-width:40%;overflow:auto;border-left:1px solid #bbb;background:#fafafa;padding:10px;box-sizing:border-box}
aside h2{font-size:14px;margin:12px 0 4px}aside h2:first-child{margin-top:0}
aside dl{margin:0}aside dt{font-weight:600;margin-top:6px}aside dd{margin:0;overflow-wrap:anywhere}
.comment{border-top:1px solid #ddd;padding:6px 0;white-space:pre-wrap;overflow-wrap:anywhere}.comment.reply{margin-left:14px}
.comment small{display:block;color:#555}.hint{color:#555}
:focus-visible{outline:2px solid #0b57d0;outline-offset:1px}
@media (max-width:640px){#body{flex-direction:column}aside{width:auto;max-width:none;max-height:40%;border-left:0;border-top:1px solid #bbb}}
</style></head><body>
<nav role="tablist" aria-label="Pages">"####;

const MID: &str = r####"<span class="tools"><button type="button" id="zin" aria-label="Zoom in">+</button><button type="button" id="zout" aria-label="Zoom out">&minus;</button><button type="button" id="zfit" aria-label="Fit the page to the window">Fit</button></span></nav>
<div id="body"><div id="view" tabindex="0" role="img" aria-label="The drawing. Drag to move, scroll to zoom, click a shape for its details."><div id="stage">"####;

const AFTER_STAGE: &str = r####"</div></div>
<aside aria-live="polite" id="side"><p class="hint">Click a shape to see its text and data. This file is read only.</p></aside></div>
<script type="application/json" id="share-data">"####;

const SCRIPT: &str = r####"</script>
<script>
(function(){
var data=JSON.parse(document.getElementById('share-data').textContent);
var view=document.getElementById('view'),stage=document.getElementById('stage'),side=document.getElementById('side');
var tabs=[].slice.call(document.querySelectorAll('nav button.tab')),svgs=[].slice.call(stage.querySelectorAll('svg.share-page'));
var cur=0,scale=1,ox=0,oy=0,picked=null;
function apply(){stage.style.transform='translate('+ox+'px,'+oy+'px) scale('+scale+')'}
function size(){var s=svgs[cur];return s?[parseFloat(s.getAttribute('width'))||s.clientWidth||1,parseFloat(s.getAttribute('height'))||s.clientHeight||1]:[1,1]}
function fit(){var d=size(),w=view.clientWidth||1,h=view.clientHeight||1;scale=Math.min(w/d[0],h/d[1],1);ox=(w-d[0]*scale)/2;oy=(h-d[1]*scale)/2;apply()}
function zoom(f,cx,cy){var n=Math.max(0.05,Math.min(20,scale*f));if(cx===undefined){cx=view.clientWidth/2;cy=view.clientHeight/2}ox=cx-(cx-ox)*(n/scale);oy=cy-(cy-oy)*(n/scale);scale=n;apply()}
function text(parent,tag,t,cls){var e=document.createElement(tag);if(cls)e.className=cls;e.textContent=t;parent.appendChild(e);return e}
function comments(page,vid){
  var list=(data.comments||[]).filter(function(c){return c.page===page&&(vid===null?true:String(c.shape)===String(vid))});
  if(!list.length)return;
  text(side,'h2',vid===null?'Comments on this page':'Comments on this shape');
  var ids={};list.forEach(function(c){ids[c.id]=true});
  function add(c,depth){var d=document.createElement('div');d.className='comment'+(depth?' reply':'');
    text(d,'small',(c.author||'')+(c.date?', '+c.date.replace('T',' '):''));text(d,'span',c.text);side.appendChild(d);
    list.filter(function(r){return r.parent===c.id}).forEach(function(r){add(r,depth+1)})}
  list.filter(function(c){return !c.parent||!ids[c.parent]}).forEach(function(c){add(c,0)});
}
function show(vid){
  side.textContent='';
  var info=vid===null?null:(data.pages[cur].shapes[vid]||{});
  if(vid===null){text(side,'p','Click a shape to see its text and data. This file is read only.','hint')}
  else{
    text(side,'h2',info.name||('Shape '+vid));
    if(info.text)text(side,'p',info.text);
    if(info.data&&info.data.length){var dl=document.createElement('dl');info.data.forEach(function(r){text(dl,'dt',r.label);text(dl,'dd',r.value)});side.appendChild(dl)}
    else text(side,'p','No shape data.','hint');
  }
  comments(cur,vid);
  if((data.comments||[]).filter(function(c){return c.page===cur}).length&&vid!==null)text(side,'p','Click an empty place for the comments of the page.','hint');
}
function pick(g){if(picked)picked.classList.remove('picked');picked=g;if(g)g.classList.add('picked');show(g?g.getAttribute('data-vid'):null)}
function page(i){cur=i;tabs.forEach(function(t,k){t.setAttribute('aria-selected',String(k===i))});svgs.forEach(function(s,k){s.style.display=k===i?'block':'none'});pick(null);fit()}
tabs.forEach(function(t,i){t.addEventListener('click',function(){page(i)})});
document.getElementById('zin').onclick=function(){zoom(1.25)};document.getElementById('zout').onclick=function(){zoom(0.8)};document.getElementById('zfit').onclick=fit;
view.addEventListener('wheel',function(e){e.preventDefault();var r=view.getBoundingClientRect();zoom(e.deltaY<0?1.15:1/1.15,e.clientX-r.left,e.clientY-r.top)},{passive:false});
var down=null,moved=false;
view.addEventListener('pointerdown',function(e){down={x:e.clientX,y:e.clientY,ox:ox,oy:oy};moved=false;view.classList.add('drag');view.setPointerCapture(e.pointerId)});
view.addEventListener('pointermove',function(e){if(!down)return;var dx=e.clientX-down.x,dy=e.clientY-down.y;if(Math.abs(dx)+Math.abs(dy)>3)moved=true;ox=down.ox+dx;oy=down.oy+dy;apply()});
view.addEventListener('pointerup',function(e){view.classList.remove('drag');if(down&&!moved){var g=e.target.closest&&e.target.closest('g[data-vid]');pick(g)}down=null});
view.addEventListener('keydown',function(e){var k=e.key;if(k==='+'||k==='=')zoom(1.25);else if(k==='-')zoom(0.8);else if(k==='0')fit();else if(k==='ArrowLeft')ox+=40,apply();else if(k==='ArrowRight')ox-=40,apply();else if(k==='ArrowUp')oy+=40,apply();else if(k==='ArrowDown')oy-=40,apply();else return;e.preventDefault()});
window.addEventListener('resize',fit);
page(0);
})();
</script>
</body></html>
"####;

fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// JSON text that is safe inside a `<script>` element: no `</script`, no `<!--`.
fn script_json(value: &Value) -> String {
    value.to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
}

impl Engine {
    /// The read-only share file of the drawing (see the module comment).
    pub fn export_share_file(&self) -> Result<ShareFile, String> {
        let document = self.document().ok_or("no document")?;
        let count = document.pages.len();
        let names: Value = serde_json::from_str(&self.page_names_json()?).map_err(|e| e.to_string())?;
        let mut tabs = String::new();
        let mut stage = String::new();
        let mut pages_json = Vec::new();
        let mut with_data = 0usize;
        for p in 0..count {
            let name = names.get(p).and_then(Value::as_str).filter(|n| !n.is_empty()).map_or_else(|| format!("Page {}", p + 1), str::to_string);
            let mut svg = crate::webpage::page_svg(self, p)?;
            if svg.starts_with("<?xml") {
                if let Some(end) = svg.find('>') {
                    svg = svg[end + 1..].trim_start_matches(is_js_space).to_string();
                }
            }
            svg = prefix_ids(&svg, &format!("p{p}-"));
            // a marker class so the script finds the page's own svg
            svg = svg.replacen("<svg ", "<svg class=\"share-page\" ", 1);
            stage.push_str(&svg);
            tabs.push_str(&format!("<button type=\"button\" class=\"tab\" role=\"tab\" aria-selected=\"{}\">{}</button>", p == 0, esc(&name)));
            let mut shapes = serde_json::Map::new();
            for shape in &document.pages[p].shapes {
                let Some(vid) = shape.visio_id.as_deref() else { continue };
                let rows: Vec<Value> = shape.data.iter().filter(|row| row.invisible == 0).map(|row| json!({"label": if row.label.is_empty() { &row.name } else { &row.label }, "value": row.value})).collect();
                if rows.is_empty() && shape.label.is_empty() {
                    continue;
                }
                if !rows.is_empty() {
                    with_data += 1;
                }
                shapes.insert(vid.to_string(), json!({"name": "", "text": shape.label, "data": rows}));
            }
            pages_json.push(json!({"name": name, "shapes": shapes}));
        }
        let comments: Vec<Value> = serde_json::from_str::<Value>(&self.comments_json()?).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        let kept: Vec<Value> = comments
            .iter()
            .map(|c| {
                let mut entry = json!({"id": c["id"], "author": c["author"], "date": c["date"], "page": c["page"], "shape": c["shape"], "text": c["text"]});
                if let Some(parent) = c.get("parent") {
                    entry["parent"] = parent.clone();
                }
                entry
            })
            .collect();
        let title = names.get(0).and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or("Drawing").to_string();
        let data = json!({"pages": pages_json, "comments": kept});
        let html = format!("{HEAD}{}{STYLE}{tabs}{MID}{stage}{AFTER_STAGE}{}{SCRIPT}", esc(&title), script_json(&data));
        Ok(ShareFile { html, pages: count, shapes_with_data: with_data, comments: kept.len() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_in_a_script_cannot_end_the_script_or_open_a_comment() {
        let text = script_json(&json!({"t": "a </script><!-- b \u{2028}"}));
        assert!(!text.contains("</script") && !text.contains("<!--") && !text.contains('\u{2028}'), "{text}");
        let back: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back["t"], "a </script><!-- b \u{2028}", "and it reads back as it was");
    }

    #[test]
    fn names_are_escaped_for_html() {
        assert_eq!(esc("a<b>&\"c\""), "a&lt;b&gt;&amp;&quot;c&quot;");
    }
}
