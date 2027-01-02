import {Composition} from 'remotion';
import {Showcase} from './Showcase';

export function Root() {
  return <>
    <Composition id="OnebarShowcase16x9" component={Showcase} durationInFrames={2100} fps={60} width={1920} height={1080}/>
    <Composition id="OnebarShowcase9x16" component={Showcase} durationInFrames={2100} fps={60} width={1080} height={1920}/>
  </>;
}
