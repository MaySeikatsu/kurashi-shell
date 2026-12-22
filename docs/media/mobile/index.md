# The mobile shell in pictures

`frontends/mobile/` (W116): the shell for a phone, a handheld and a tablet, on the same daemon as the desktop shell. The
brief is `docs/ux/mobile.md`, how to run it `docs/ux/mobile-build.md`. Everything here is made-up data in a sandbox: the
single screens on nested niri, the pairs and the pictures with a marked control on headless sway (nested niri has one output
and passes no keys to a panel). Taken by `frontends/mobile/dev/shots.sh`, `dev/sway-pair.sh` and
`SHOTS=1 test-mobile-keys.sh`, shown at two thirds. No picture comes from a device yet.

## Two screens (a handheld with a second one, such as the AYN Thor)

| <img src="pair-home.webp" width="440" alt="Two screens: Home above, the Deck below"> | <img src="pair-game.webp" width="440" alt="A game above, the controls below"> |
|:-:|:-:|
| Two screens: Home above, the Deck below | A game above, the controls below |

| <img src="pair-tasks.webp" width="290" alt="A game above, the windows below"> | <img src="pair-dimmed.webp" width="290" alt="Left alone beside a game, the Deck rests"> | <img src="pair-lock.webp" width="290" alt="The lock: the clock above, the keys below"> |
|:-:|:-:|:-:|
| A game above, the windows below | Left alone beside a game, the Deck rests | The lock: the clock above, the keys below |

| <img src="deck-apps.webp" width="290" alt="The Deck: apps"> | <img src="deck-controls.webp" width="290" alt="The Deck: controls"> | <img src="deck-notices.webp" width="290" alt="The Deck: notices"> |
|:-:|:-:|:-:|
| The Deck: apps | The Deck: controls | The Deck: notices |

## One screen, held upright

| <img src="phone-home.webp" width="210" alt="Home: the clock, what plays, the favourites (the dock's list) and the search"> | <img src="phone-shade.webp" width="210" alt="The shade, pulled from the top: controls, levels, media, notices"> | <img src="phone-drawer.webp" width="210" alt="The drawer, pulled from the foot"> | <img src="phone-drawer-search.webp" width="210" alt="The search with the shell's own keys"> |
|:-:|:-:|:-:|:-:|
| Home: the clock, what plays, the favourites (the dock's list) and the search | The shade, pulled from the top: controls, levels, media, notices | The drawer, pulled from the foot | The search with the shell's own keys |

| <img src="phone-tasks.webp" width="210" alt="The open windows with their last pictures"> | <img src="phone-headsup.webp" width="210" alt="A notice that has just come"> | <img src="phone-lock.webp" width="210" alt="The lock: digits first, letters behind abc"> | <img src="state-page-wifi.webp" width="210" alt="A control's own page"> |
|:-:|:-:|:-:|:-:|
| The open windows with their last pictures | A notice that has just come | The lock: digits first, letters behind `abc` | A control's own page |

| <img src="phone-home-dark.webp" width="210" alt="Home, dark"> | <img src="phone-shade-dark.webp" width="210" alt="The shade, dark"> | <img src="ja-home.webp" width="210" alt="Home in Japanese"> | <img src="ja-shade.webp" width="210" alt="The shade in Japanese"> |
|:-:|:-:|:-:|:-:|
| Home, dark | The shade, dark | Home in Japanese | The shade in Japanese |

## One screen, held across

| <img src="wide-home.webp" width="440" alt="Home"> | <img src="wide-shade.webp" width="440" alt="The shade: controls beside notices"> |
|:-:|:-:|
| Home | The shade: controls beside notices |

| <img src="wide-drawer.webp" width="290" alt="The drawer: the keys beside the apps"> | <img src="wide-tasks.webp" width="290" alt="The open windows"> | <img src="wide-lock.webp" width="290" alt="The lock"> |
|:-:|:-:|:-:|
| The drawer: the keys beside the apps | The open windows | The lock |

| <img src="tablet-home.webp" width="440" alt="Home on a tablet"> | <img src="tablet-shade.webp" width="440" alt="The shade on a tablet"> |
|:-:|:-:|
| Home on a tablet | The shade on a tablet |

## By keys alone (a pad's D-pad, or a keyboard)

| <img src="keys-home.webp" width="250" alt="Home by D-pad: the marked app"> | <img src="keys-tasks.webp" width="250" alt="The tasks by D-pad"> | <img src="keys-lock.webp" width="250" alt="The lock by D-pad, on the lower screen"> |
|:-:|:-:|:-:|
| Home by D-pad: the marked app | The tasks by D-pad | The lock by D-pad, on the lower screen |

## Some of its states

| <img src="state-hold-menu.webp" width="210" alt="The menu of an app held"> | <img src="state-session-armed.webp" width="210" alt="The session sheet, asking once more"> | <img src="state-polkit.webp" width="210" alt="A password asked for by a program"> |
|:-:|:-:|:-:|
| The menu of an app held | The session sheet, asking once more | A password asked for by a program |

| <img src="state-offline.webp" width="210" alt="The daemon is gone: the last values, dimmed"> | <img src="state-large-shade.webp" width="210" alt="Large text"> |
|:-:|:-:|
| The daemon is gone: the last values, dimmed | Large text |

## Other looks (the desktop's, unchanged)

| <img src="look-kanso-light-home.webp" width="210" alt="kanso"> | <img src="look-kanso-light-shade.webp" width="210" alt="kanso"> | <img src="look-kanso-dark-home.webp" width="210" alt="kanso, dark"> | <img src="look-kanso-dark-shade.webp" width="210" alt="kanso, dark"> |
|:-:|:-:|:-:|:-:|
| kanso | kanso | kanso, dark | kanso, dark |

| <img src="look-material-light-home.webp" width="210" alt="material"> | <img src="look-material-light-shade.webp" width="210" alt="material"> | <img src="look-win95-light-home.webp" width="210" alt="win95"> | <img src="look-glass-dark-home.webp" width="210" alt="glass, dark"> |
|:-:|:-:|:-:|:-:|
| material | material | win95 | glass, dark |
