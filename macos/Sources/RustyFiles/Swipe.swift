import AppKit

/// A scroll view whose two-finger swipe left or right goes back or forward, as in Finder and
/// Safari (Windows has the mouse's back and forward buttons; issue 430). It follows the
/// system's Trackpad › "Swipe between pages" (NSEvent.isSwipeTrackingFromScrollEventsEnabled)
/// and Settings › Behaviours › "Swipe to go back and forward". A list that can still scroll
/// sideways in that direction scrolls first; the swipe takes over at its edge.
@MainActor
final class SwipeScrollView: NSScrollView {
    /// Back (true) or forward (false), and whether there is somewhere to go.
    var onSwipe: ((Bool) -> Void)?
    var canSwipe: ((Bool) -> Bool)?

    override func scrollWheel(with event: NSEvent) {
        guard event.phase == .began, AppSettings.swipeNavigation, NSEvent.isSwipeTrackingFromScrollEventsEnabled,
            abs(event.scrollingDeltaX) > abs(event.scrollingDeltaY), onSwipe != nil
        else { return super.scrollWheel(with: event) }
        // fingers moving right (a positive delta) is "back", as in Safari and Finder
        let back = event.scrollingDeltaX > 0
        guard canSwipe?(back) ?? false, !canScrollSideways(towardsStart: back) else { return super.scrollWheel(with: event) }
        let canBack = canSwipe?(true) ?? false, canForward = canSwipe?(false) ?? false
        var done = false
        event.trackSwipeEvent(
            options: [.lockDirection, .clampGestureAmount], dampenAmountThresholdMin: canForward ? -1 : 0, max: canBack ? 1 : 0
        ) { [weak self] amount, phase, isComplete, _ in
            guard phase == .ended, !done else { return }
            done = true
            // (a swipe that went far enough; one let go too soon springs back and goes nowhere)
            if isComplete || abs(amount) >= 1 {
                MainActor.assumeIsolated { self?.onSwipe?(amount > 0) }
            }
        }
    }

    /// The document can still move sideways towards its start (back) or its end (forward).
    private func canScrollSideways(towardsStart: Bool) -> Bool {
        guard let doc = documentView else { return false }
        let visible = contentView.bounds, width = doc.frame.width
        guard width > visible.width + 1 else { return false }
        return towardsStart ? visible.minX > 0.5 : visible.maxX < width - 0.5
    }
}
