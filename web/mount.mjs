import {mountBinaryStudio} from './binary-studio.mjs';

export function mount(host) {
  return mountBinaryStudio(host, {
    name: 'OxyBrush',
    extension: '.oxb',
    openExtensions: ['.oxb'],
    multipleProjects: true,
  });
}
