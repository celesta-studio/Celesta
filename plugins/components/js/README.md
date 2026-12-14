# @celesta-plugin/components

High-level components for Celesta compositions: FrameChrome (corner brackets, title, timecode, chapter, and progress bar around the picture), PatternBackground (dots, grids, stripes, and custom repeating patterns), Panel (a sized box with background, border, padding, shadow, and clip), Badge (a label or chip sized from its measured text), Counter and StatCard (counting numbers, on their own or on a card), BarChart and Ranking (horizontal bars that grow while their values count up), MediaFrame (an image or a video fitted into a framed box with a caption), CaptionTrack (timed captions from data on a band, optionally lit word by word and paged), Motion (an element's entrance, hold, and exit in one wrapper), TitleCard (a title screen with a kicker, chapter number, title, and subtitle), TypewriterText (text typed out with a measured caret), and Callout (a measured note box with a line and arrowhead to a target point).

It is part of [Celesta](https://github.com/celesta-studio/Celesta). A composition does not install it: Celesta includes the plugin `components` and resolves `@celesta-plugin/components` to it.
Install it, with `@types/react`, for the types and tests of code kept
outside Celesta, such as a plugin's module, at the version of the Celesta
you build for, such as Celesta 0.12 (pre-releases are under the `next` tag):

```sh
npm install --save-dev @celesta-plugin/components@~0.12.0 @types/react
```

See [the user guide](https://celesta.natsuneko.cat/en/docs/).
