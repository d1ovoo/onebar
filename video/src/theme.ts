import {loadFont as loadSpace} from '@remotion/google-fonts/SpaceGrotesk';
import {loadFont as loadMono} from '@remotion/google-fonts/JetBrainsMono';

export const color = {
  bg: '#0C111D',
  card: '#172136',
  blue: '#4F8BFF',
  text: '#EDF2FA',
  muted: '#A4B3CE',
  edge: '#334564',
  steel: '#C1D8F3',
};

export const sheen = 'linear-gradient(122deg, #273955 0%, #172136 33%, #172136 70%, #23324B 100%)';
export const metal = 'linear-gradient(115deg, #4F8BFF 0%, #8DB4F8 54%, #D0E2FE 73%, #6298F8 100%)';
export const emblem = {
  viewBox: '0 0 25 23',
  active: 'M0 17h5v6H0z',
  inactive: 'M6.5 12h5v11h-5zM13 6h5v17h-5zM19.5 0h5v23h-5z',
};

export const space = loadSpace('normal', {weights: ['400', '500', '600', '700'], subsets: ['latin']}).fontFamily;
export const mono = loadMono('normal', {weights: ['400', '600'], subsets: ['latin']}).fontFamily;
