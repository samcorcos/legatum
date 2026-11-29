# Compact map controls must not dictate their popover's width

The selected-unit Lens chip had its own intrinsic popover width, but enabling Yields or choosing Settle removed chip mode. The remaining compact chooser stretched between its narrow toggle's left and right edges. Its heading wrapped repeatedly, while the Yields row's no-wrap legend painted outside the border (#506).

Give every desktop compact chooser an intrinsic width with a readable minimum and viewport maximum, rather than sizing it from the trigger. Clamp the chip-positioned variant to the space remaining beside the selection dock. Let the controls and Yields legend wrap inside that box. The phone sheet keeps its existing layout. Browser regression checks measure both element bounds and text ranges after toggling Yields and Settle; merely asserting that a button is visible does not detect text painting outside its container.
