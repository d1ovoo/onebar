import {ramp, usePortrait} from '../design';
import {color} from '../theme';
import land from '../world-land.json';

const places = [
  [-119, 39], [-101, 20], [-75, 5], [-48, -12], [-65, -30],
  [-5, 33], [-12, 13], [1, 9], [30, 3], [34, -16], [24, -29],
  [48, 32], [68, 33], [79, 23], [90, 25], [105, 19], [121, 14], [119, -5],
  [146, -31], [29, 47], [92, 47],
].map(([lon, lat]) => [(lon + 180) * 1000 / 360, (85 - lat) * 3]);

const links = [[1, 2], [2, 3], [3, 4], [6, 7], [7, 8], [8, 9], [9, 10], [11, 12], [12, 13], [13, 14], [14, 15], [15, 16], [16, 17]];

export function World({frame}: {frame: number}) {
  const tall = usePortrait();
  const appear = ramp(frame, 66, 122);
  const close = ramp(frame, 358, 470) * (1 - ramp(frame, 1300, 1420));
  const access = ramp(frame, 812, 1040);
  const sharing = ramp(frame, 1370, 1570);
  const end = 1 - ramp(frame, 1748, 1790);
  const zoomOut = ramp(frame, 1300, 1420);
  const y = tall ? 42 - close * 13 - zoomOut * 6 : 43 - close * 4 - zoomOut * 9;
  const width = tall ? 1010 : 1550;
  const radius = access * 690;
  return <svg viewBox="0 0 1000 435" width={width} height={width * .435} aria-hidden="true" style={{
    position: 'absolute', left: '50%', top: `${y}%`, overflow: 'visible',
    transform: `translate(-50%, -50%) translateX(${close * -50}px) scale(${1 + close * .56})`,
    opacity: appear * end * (1 - close * .75 + sharing * .04 + access * (1 - zoomOut) * .24),
  }}>
    <defs>
      <path id="world-land" d={land}/>
      <clipPath id="world-shores"><use href="#world-land"/></clipPath>
      <pattern id="world-dots" width="4.5" height="4.5" patternUnits="userSpaceOnUse">
        <circle cx="2.25" cy="2.25" r=".7" fill="#80a8e6" opacity=".52"/>
      </pattern>
      <radialGradient id="world-wave">
        <stop offset=".72" stopColor={color.blue} stopOpacity="0"/>
        <stop offset=".94" stopColor={color.blue} stopOpacity=".22"/>
        <stop offset="1" stopColor={color.blue} stopOpacity="0"/>
      </radialGradient>
    </defs>
    <use href="#world-land" fill="#14223a" stroke="#6285b6" strokeWidth=".55"/>
    <use href="#world-land" fill="url(#world-dots)"/>
    {access > 0 && access < 1 && <g>
      <circle cx="537" cy="236" r={radius} fill="url(#world-wave)" clipPath="url(#world-shores)"/>
      <circle cx="537" cy="236" r={radius} fill="none" stroke={color.blue} strokeWidth=".65" opacity={(1 - access) * .58}/>
    </g>}
    {links.map(([a, b], i) => {
      const [x, y] = places[a];
      const [tx, ty] = places[b];
      const on = ramp(sharing, i / 23, .38 + i / 23);
      return <path key={a} d={`M${x},${y} Q${(x + tx) / 2},${Math.min(y, ty) - 30} ${tx},${ty}`} pathLength="1"
        stroke="#80adff" strokeWidth="1.05" fill="none" opacity={on * .68} strokeDasharray="1" strokeDashoffset={1 - on}/>;
    })}
    {places.map(([x, y], i) => {
      const delay = Math.hypot(x - 537, y - 236);
      const lit = ramp(radius, delay, delay + 36);
      const on = ramp(frame, 100 + i * 3, 133 + i * 3);
      const pulse = ((frame + i * 8) % 105 + 105) % 105 / 105;
      return <g key={i} transform={`translate(${x} ${y})`} opacity={on}>
        <circle r={3 + lit * 6 + pulse * 9} fill="none" stroke={lit > .5 ? color.blue : '#a0b7d3'} strokeWidth=".85"
          opacity={(1 - pulse) * (.32 + lit * .46)} strokeDasharray={lit > .5 ? undefined : '4 3'}/>
        <circle r={lit > .5 ? 9 : 4} fill={color.blue} opacity={.09 + lit * .26}/>
        <circle r={2 + lit * .7} fill={lit > .5 ? '#e0ecff' : '#99b8e8'}/>
      </g>;
    })}
  </svg>;
}
