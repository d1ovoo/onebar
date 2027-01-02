import {useCurrentFrame} from 'remotion';
import {between, Copy, Emblem, Label, Panel, Rise, settle, Stage, Title, usePortrait} from '../design';
import {color, metal, mono} from '../theme';

const oak = 'onebar oak ks3 maths';
const site = 'onebar site';
const typed = (command: string, f: number, at: number) => command.slice(0, Math.max(0, Math.floor((f - at) / 3) + 1));

export function Compress() {
  const f = useCurrentFrame();
  const vertical = usePortrait();
  const morph = settle(f);
  const chrome = between(f, 7, 34);
  const compress = settle(f, 142);
  const first = typed(oak, f, 37);
  const second = typed(site, f, 106);
  return <Stage style={{
    display: 'grid', gridTemplateColumns: vertical ? '1fr' : '1fr 760px',
    gap: vertical ? 70 : 86, alignItems: 'center', alignContent: 'center',
  }}>
    <div>
      <Rise delay={10}><Label style={{marginBottom: 29}}>02 &nbsp;/&nbsp; Compression</Label></Rise>
      <Rise delay={17}><Title size={vertical ? 104 : 111}>Same lessons.<br/>Far less data.</Title></Rise>
      <Rise delay={143}>
        <div style={{fontSize: vertical ? 121 : 126, lineHeight: 1, marginTop: 33, fontWeight: 700, letterSpacing: '-.078em', color: color.blue}}>25× smaller</div>
        <Copy style={{marginTop: 20, maxWidth: 620}}>Six-lesson Wikimedia benchmark · 32 min total. About <b style={{color: color.text}}>2.6 MB per 10 min.</b></Copy>
      </Rise>
    </div>
    <Panel style={{borderRadius: 30 + (1 - morph) * 25, padding: vertical ? 50 : 42, transform: `translateY(${(1 - morph) * 20}px)`}}>
      <div style={{height: 59 + (1 - morph) * 94, display: 'flex', alignItems: 'center', justifyContent: 'space-between', borderBottom: '1px solid #4c5e7a', paddingBottom: 21, position: 'relative'}}>
        <div style={{opacity: 1 - chrome, position: 'absolute', top: 12, left: 0}}>
          <Label style={{fontSize: 23}}>9:41</Label>
        </div>
        <div style={{display: 'flex', alignItems: 'center', gap: 12, opacity: chrome}}>
          {[.9, .48, .25].map((opacity) => <div key={opacity} style={{height: 9, width: 9, borderRadius: '50%', background: color.blue, opacity}}/>)}
        </div>
        <Label style={{fontSize: 17, opacity: chrome}}>onebar / terminal</Label>
        <Emblem size={25 + (1 - morph) * 125} glow={chrome < .8}/>
      </div>
      <div style={{fontFamily: mono, fontSize: vertical ? 34 : 32, lineHeight: 1.72, minHeight: 116, color: color.text, marginTop: 22, paddingBottom: 17}}>
        <div><span style={{color: color.blue}}>$ </span>{first}{f >= 37 && f < 106 && <span style={{color: color.blue}}>▍</span>}</div>
        {f >= 106 && <div><span style={{color: color.blue}}>$ </span>{second}{f < 143 && <span style={{color: color.blue}}>▍</span>}</div>}
      </div>
      <div style={{borderTop: '1px solid #4c5e7a', paddingTop: 28}}>
        <div style={{display: 'flex', justifyContent: 'space-between', alignItems: 'center'}}>
          <Label style={{fontSize: 17}}>Original videos</Label>
          <span style={{fontSize: 37, fontWeight: 700, letterSpacing: '-.05em'}}>218 MB</span>
        </div>
        <div style={{height: 10, background: '#7893bd', borderRadius: 12, marginTop: 12}}/>
        <div style={{opacity: between(f, 133, 151), marginTop: 26}}>
          <div style={{display: 'flex', justifyContent: 'space-between', alignItems: 'center'}}>
            <Label style={{color: color.steel, fontSize: 17}}>AV1 + Opus</Label>
            <span style={{fontSize: 37, fontWeight: 700, letterSpacing: '-.05em', color: color.blue}}>8.6 MB</span>
          </div>
          <div style={{height: 10, borderRadius: 12, background: '#0B1424', marginTop: 12}}>
            <div style={{height: '100%', width: `${100 - 96.1 * compress}%`, borderRadius: 12, background: metal, boxShadow: '0 0 24px #4f8bff99'}}/>
          </div>
        </div>
      </div>
    </Panel>
  </Stage>;
}
