/// <reference types="vite/client" />

// Изображения импортируются как URL-строки (Vite asset handling).
declare module "*.png" {
  const src: string;
  export default src;
}
declare module "*.jpg" {
  const src: string;
  export default src;
}
declare module "*.svg" {
  const src: string;
  export default src;
}
