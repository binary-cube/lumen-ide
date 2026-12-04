# The tool windows (`ui_components::tools`)

The module that holds what a window on the window's sides is made of, in two parts:

- [`tools::window`](tool-window.md): what one registers to have its button, its place and
  its header (`ToolWindowProvider`, `Dock`, `ToolContent`).
- [`tools::panel`](tool-panel.md): the panel it shows there (`ToolPanel`, `KeyReach`).
