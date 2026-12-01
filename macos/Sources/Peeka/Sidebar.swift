import AppKit

/// The sidebar (workspace.rs `sidebar`): Home, "Pinned" and its folders, the drives, Trash;
/// Settings below a divider at the bottom. Items are 32 high, rounded 6; the selected one
/// stands on a glass lens that slides from item to item (HyperGlass's sidebar lens). No
/// background of its own: the window's glass shows.
@MainActor
final class SidebarView: FlippedView {
    enum Kind { case home, place, pinned, cloud, drive, tag, tree, trash, settings, header }

    struct Item {
        let kind: Kind
        let title: String
        let icon: String
        let url: URL?
        /// A tag's colour (drawn as a dot in place of the icon).
        var color: NSColor? = nil
        /// The folder tree: how deep, and whether it has folders inside (a chevron).
        var depth = 0
        var expandable = false
        /// The "Pinned" header: folders dropped on it get pinned (workspace.rs `pin_dropped`).
        var pinHeader = false
        var expanded = false
        /// A drive: how full it is (0…1) and "used / total", for its bar.
        var used: Double? = nil
        var space: String? = nil
        /// A drive that can be ejected: an eject button at the end of its row (Windows issue 406).
        var ejectable = false
    }

    /// A USB stick, a disc, a disk image, a server: what macOS can eject.
    static func isEjectable(_ url: URL) -> Bool {
        let v = try? url.resourceValues(forKeys: [.volumeIsEjectableKey, .volumeIsRemovableKey, .volumeIsLocalKey, .volumeIsInternalKey])
        return v?.volumeIsEjectable == true || v?.volumeIsRemovable == true || v?.volumeIsLocal == false || v?.volumeIsInternal == false
    }

    /// The folder tree's open folders (paths), kept across starts.
    private var expanded: Set<String> = Set(UserDefaults.standard.stringArray(forKey: "treeExpanded") ?? []) {
        didSet { UserDefaults.standard.set(Array(expanded), forKey: "treeExpanded") }
    }

    func toggle(_ item: Item) {
        guard let p = item.url?.standardizedFileURL.path else { return }
        if expanded.contains(p) { expanded.remove(p) } else { expanded.insert(p) }
        reload()
    }

    /// The folders inside `dir` (not hidden, not packages), by name.
    private static func subfolders(_ dir: URL) -> [URL] {
        let keys: [URLResourceKey] = [.isDirectoryKey, .isPackageKey, .isHiddenKey]
        let all = (try? FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: keys, options: [.skipsHiddenFiles])) ?? []
        return all.filter {
            let v = try? $0.resourceValues(forKeys: Set(keys))
            return v?.isDirectory == true && v?.isPackage != true
        }
        .sorted { $0.lastPathComponent.localizedStandardCompare($1.lastPathComponent) == .orderedAscending }
        .prefix(400).map { $0 }
    }

    private func treeItems(_ dir: URL, depth: Int, title: String? = nil, icon: String = "folder") -> [Item] {
        let path = dir.standardizedFileURL.path
        let open = expanded.contains(path)
        let kids = open ? Self.subfolders(dir) : []
        let hasKids = open ? !kids.isEmpty : true
        var out = [Item(kind: .tree, title: title ?? FileManager.default.displayName(atPath: path), icon: icon, url: dir,
                        depth: depth, expandable: hasKids, expanded: open)]
        for k in kids { out += treeItems(k, depth: depth + 1) }
        return out
    }

    /// Appearance › Follow the open folder: the tree opens down to it.
    func follow(_ url: URL) {
        guard AppSettings.showsSection(.tree), AppSettings.treeFollows, url.isFileURL else { return }
        let target = url.standardizedFileURL.path
        let roots = [FileManager.default.homeDirectoryForCurrentUser.standardizedFileURL.path, "/"]
        guard let root = roots.first(where: { target == $0 || target.hasPrefix($0 == "/" ? "/" : $0 + "/") }) else { return }
        var add: [String] = []
        // by path, so it ends at "/" whatever a URL above the root comes back as (issue 429:
        // "/.." and then "/../.." made the same walk endless, here on the main thread)
        var d = (target as NSString).deletingLastPathComponent
        while d.count >= root.count, d.hasPrefix(root) {
            add.append(d)
            if d == root || d == "/" { break }
            let up = (d as NSString).deletingLastPathComponent
            if up.isEmpty || up == d { break }
            d = up
        }
        let new = Set(add).subtracting(expanded)
        guard !new.isEmpty else { return }
        expanded.formUnion(new)
        reload()
    }

    var onSelect: ((Item) -> Void)?
    var onEject: ((URL) -> Void)?
    var onOpenInNewTab: ((URL) -> Void)?
    var onOpenInNewWindow: ((URL) -> Void)?
    var onDiskUsage: ((URL) -> Void)?

    /// The menu of a folder in the sidebar, which the address bar's segments show too (issue
    /// 331): open here / in a new tab / in a new window, pin, copy the path, Terminal,
    /// Properties and Disk usage. Callers add their own items to the end.
    func folderMenu(_ url: URL, pinnable: Bool = true, open: @escaping () -> Void) -> MenuBuilder {
        let b = MenuBuilder()
        b.add(String(localized: "Open"), "square-arrow-out-up-right", open)
        b.add(String(localized: "Open in new tab"), "square-plus") { [weak self] in self?.onOpenInNewTab?(url) }
        b.add(String(localized: "Open in new window"), "app-window") { [weak self] in self?.onOpenInNewWindow?(url) }
        b.separator()
        if pinnable {
            let pinned = MenuActions.isPinned(url)
            b.add(pinned ? String(localized: "Unpin from sidebar") : String(localized: "Pin to sidebar"), pinned ? "pin-off" : "pin") {
                MenuActions.setPinned(url, !pinned)
            }
        }
        b.add(String(localized: "Copy path"), "clipboard-copy") { MenuActions.copyPaths([url]) }
        b.add(String(localized: "Open in Terminal"), "square-terminal") { MenuActions.openInTerminal(url) }
        b.add(String(localized: "Properties"), "wrench", key: "i") { PropertiesWindow.show([url]) }
        b.add(String(localized: "Disk usage"), "chart-pie") { [weak self] in self?.onDiskUsage?(url) }
        return b
    }
    var selectedURL: URL? {
        didSet {
            if let u = selectedURL, u != oldValue { follow(u) }
            list.needsDisplay = true
            bottom.needsDisplay = true
            placeLens(animated: true)
        }
    }

    private let scroll = NSScrollView()
    /// The scrolled content: the lens, and over it the items.
    private let document = FlippedView()
    /// A row's lens: 32 high, so rounded 14 (glass.rs `LENS_MAX_RADIUS`).
    private let lens = LensView(cornerRadius: 14)
    private let list = SidebarListView()
    private let divider = Divider()
    private let bottom = SidebarListView()

    override init(frame: NSRect) {
        super.init(frame: frame)
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        scroll.scrollerStyle = .overlay
        document.addSubview(lens)
        document.addSubview(list)
        lens.isHidden = true
        scroll.documentView = document
        list.owner = self
        bottom.owner = self
        [scroll, divider, bottom].forEach(addSubview)
        bottom.items = [Item(kind: .settings, title: String(localized: "Settings"), icon: "settings", url: BrowserTab.settingsURL)]
        bottom.hasLens = false
        reload()
        let center = NSWorkspace.shared.notificationCenter
        for name in [NSWorkspace.didMountNotification, NSWorkspace.didUnmountNotification, NSWorkspace.didRenameVolumeNotification] {
            center.addObserver(self, selector: #selector(volumesChanged), name: name, object: nil)
        }
        NotificationCenter.default.addObserver(self, selector: #selector(volumesChanged), name: .rfPinsChanged, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(settingsChanged(_:)), name: .rfSettingsChanged, object: nil)
    }

    @objc private func settingsChanged(_ note: Notification) {
        if ["sidebarHidden", "sidebarTree", "tagList", "hiddenPlaces", "sidebarDriveSpace"].contains(AppSettings.changedKey(note)) { reload() }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    @objc private func volumesChanged() { reload() }

    /// A pinned folder's icon: the known folders have their own (on macOS icons), as in Finder.
    static func placeIcon(_ url: URL) -> String {
        let fm = FileManager.default
        let known: [(FileManager.SearchPathDirectory, String)] = [
            (.desktopDirectory, "place-desktop"), (.downloadsDirectory, "place-downloads"), (.documentDirectory, "place-documents"),
            (.picturesDirectory, "place-pictures"), (.musicDirectory, "place-music"), (.moviesDirectory, "place-movies"),
        ]
        let path = url.standardizedFileURL.path
        for (dir, icon) in known where fm.urls(for: dir, in: .userDomainMask).first?.standardizedFileURL.path == path { return icon }
        return path == fm.homeDirectoryForCurrentUser.standardizedFileURL.path ? "place-home" : "folder"
    }

    func reload() {
        let fm = FileManager.default
        var items: [Item] = [Item(kind: .home, title: String(localized: "Home"), icon: "house", url: BrowserTab.homeURL)]
        // under Home, the two folders a Mac user goes to that Finder's sidebar hides or buries
        if AppSettings.showsSection(.libraries) {
            if !AppSettings.hidesPlace(URL(fileURLWithPath: "/Applications")) {
                items.append(Item(kind: .place, title: fm.displayName(atPath: "/Applications"), icon: "app-window-mac", url: URL(fileURLWithPath: "/Applications")))
            }
            if let lib = fm.urls(for: .libraryDirectory, in: .userDomainMask).first, !AppSettings.hidesPlace(lib) {
                items.append(Item(kind: .place, title: String(localized: "Library"), icon: "library", url: lib))
            }
        }
        if AppSettings.showsSection(.pinned) {
            items.append(Item(kind: .header, title: String(localized: "Pinned"), icon: "", url: nil, pinHeader: true))
            for url in Pins.load() {
                items.append(Item(kind: .pinned, title: fm.displayName(atPath: url.path), icon: Self.placeIcon(url), url: url))
            }
        }
        // iCloud Drive and the File Provider folders (Dropbox, Google Drive, OneDrive, Box…)
        if AppSettings.showsSection(.cloud) {
            let clouds = Self.cloudPlaces()
            if !clouds.isEmpty {
                items.append(Item(kind: .header, title: String(localized: "Cloud"), icon: "", url: nil))
                items += clouds.map { Item(kind: .cloud, title: $0.title, icon: "cloud", url: $0.url) }
            }
        }
        let keys: [URLResourceKey] = [.volumeLocalizedNameKey, .volumeIsLocalKey, .volumeTotalCapacityKey, .volumeAvailableCapacityKey]
        let volumes = fm.mountedVolumeURLs(includingResourceValuesForKeys: keys, options: [.skipHiddenVolumes]) ?? []
        if !volumes.isEmpty, AppSettings.showsSection(.drives) {
            items.append(Item(kind: .header, title: String(localized: "Drives"), icon: "", url: nil))
            for v in volumes where !AppSettings.hidesPlace(v) {
                let values = try? v.resourceValues(forKeys: Set(keys))
                let icon = values?.volumeIsLocal == false ? "server" : "hard-drive"
                var item = Item(kind: .drive, title: values?.volumeLocalizedName ?? v.lastPathComponent, icon: icon, url: v)
                // a usage bar under the name (red above 90 %); a server that does not answer gets none
                if values?.volumeIsLocal != false, let total = values?.volumeTotalCapacity, total > 0, let free = values?.volumeAvailableCapacity {
                    let used = max(total - free, 0)
                    item.used = Double(used) / Double(total)
                    item.space = "\(formatSize(bytes: UInt64(used))) / \(formatSize(bytes: UInt64(total)))"
                }
                item.ejectable = Self.isEjectable(v)
                items.append(item)
            }
        }
        // the folder tree (Settings › Appearance › Sidebar sections)
        if AppSettings.showsSection(.tree) {
            items.append(Item(kind: .header, title: String(localized: "Folders"), icon: "", url: nil))
            items += treeItems(fm.homeDirectoryForCurrentUser, depth: 0, icon: "house")
            items += treeItems(URL(fileURLWithPath: "/"), depth: 0, title: (try? URL(fileURLWithPath: "/").resourceValues(forKeys: [.volumeLocalizedNameKey]).volumeLocalizedName) ?? "/", icon: "hard-drive")
        }
        // Tags (Settings › Appearance › Sidebar sections): a click lists what has the tag
        if AppSettings.showsSection(.tags), !TagStore.all.isEmpty {
            items.append(Item(kind: .header, title: String(localized: "Tags"), icon: "", url: nil))
            for t in TagStore.all {
                items.append(Item(kind: .tag, title: t.name, icon: "tag", url: TagStore.url(t.name), color: TagStore.color(t.color)))
            }
        }
        defer { needsLayout = true }
        items.append(Item(kind: .trash, title: String(localized: "Trash"), icon: "trash", url: fm.homeDirectoryForCurrentUser.appendingPathComponent(".Trash")))
        list.items = items
        needsLayout = true
    }

    /// The cloud folders this Mac syncs: iCloud Drive, then each File Provider root under
    /// ~/Library/CloudStorage by its provider's name (the account added when one has several).
    static func cloudPlaces() -> [(title: String, url: URL)] {
        let fm = FileManager.default
        let lib = fm.homeDirectoryForCurrentUser.appendingPathComponent("Library")
        var out: [(String, URL)] = []
        let icloud = lib.appendingPathComponent("Mobile Documents/com~apple~CloudDocs")
        if fm.fileExists(atPath: icloud.path) { out.append(("iCloud Drive", icloud)) }
        let roots = ((try? fm.contentsOfDirectory(at: lib.appendingPathComponent("CloudStorage"), includingPropertiesForKeys: nil, options: [.skipsHiddenFiles])) ?? [])
            .sorted { $0.lastPathComponent.localizedStandardCompare($1.lastPathComponent) == .orderedAscending }
        let names: [String: String] = ["GoogleDrive": "Google Drive", "OneDrive": "OneDrive", "Dropbox": "Dropbox", "Box": "Box", "pCloudDrive": "pCloud Drive"]
        let providers = roots.map { $0.lastPathComponent.split(separator: "-", maxSplits: 1).map(String.init) }
        for (url, parts) in zip(roots, providers) {
            let provider = names[parts[0]] ?? parts[0]
            let several = providers.filter { $0[0] == parts[0] }.count > 1
            let title = several && parts.count > 1 ? "\(provider) (\(parts[1]))" : provider
            out.append((title, url))
        }
        return out.filter { !AppSettings.hidesPlace($0.1) }
    }

    override func layout() {
        super.layout()
        // bottom block: divider (mx_2) then Settings in a px_2 py_1 wrapper
        let bottomH: CGFloat = 4 + 32 + 4
        bottom.frame = NSRect(x: 0, y: bounds.height - bottomH, width: bounds.width, height: bottomH)
        divider.frame = NSRect(x: 8, y: bottom.frame.minY - 1, width: bounds.width - 16, height: 1)
        scroll.frame = NSRect(x: 0, y: 0, width: bounds.width, height: divider.frame.minY)
        document.frame = NSRect(x: 0, y: 0, width: scroll.contentSize.width, height: max(list.contentHeight, scroll.contentSize.height))
        list.frame = document.bounds
        placeLens(animated: false)
    }

    private func placeLens(animated: Bool) {
        lens.move(to: list.selectedRect ?? .zero, animated: animated && !inLiveResize)
    }

    func clicked(_ item: Item) { onSelect?(item) }

    /// File URLs compared in their standard form; other places (Settings) as they are.
    static func norm(_ u: URL) -> URL { u.isFileURL ? u.standardizedFileURL : u }
}

/// One column of sidebar items (`px_2`, `py_1`, `gap_0p5`).
@MainActor
final class SidebarListView: HoverView {
    weak var owner: SidebarView?
    /// The item a drag is over (drawn as a drop target).
    private var dropIndex: Int? { didSet { if dropIndex != oldValue { needsDisplay = true } } }
    var items: [SidebarView.Item] = [] { didSet { needsDisplay = true } }
    /// The list in the scroll view has a lens under its selected item; the bottom one draws
    /// the Fluent selection (fill and pill) itself.
    var hasLens = true

    private func rects() -> [NSRect] {
        var y: CGFloat = 4
        return items.map { item in
            var h: CGFloat = item.kind == .header ? 12 + 16 + 4 : 32
            // a drive's bar, and its numbers under it (Settings › Show drive space in numbers)
            if item.used != nil { h = AppSettings.sidebarDriveSpace ? 54 : 38 }
            let r = NSRect(x: 8, y: y, width: bounds.width - 16, height: h)
            y += h + 2
            return r
        }
    }

    var contentHeight: CGFloat { (rects().last?.maxY ?? 0) + 4 }

    override func viewDidMoveToSuperview() {
        super.viewDidMoveToSuperview()
        registerForDraggedTypes([.fileURL] + ArchiveDrag.draggedTypes)
    }

    /// Where files dropped on item `i` go (a folder, a drive), or nil (Home, Settings).
    private func dropURL(_ i: Int) -> URL? {
        let item = items[i]
        if item.kind == .tag { return item.url }
        guard let url = item.url, url.isFileURL, item.kind != .header else { return nil }
        return url
    }

    private func dragOperation(_ info: NSDraggingInfo) -> NSDragOperation {
        let pt = convert(info.draggingLocation, from: nil)
        // near the top or the bottom edge, the list scrolls under the drag (Windows issue 301)
        if let clip = enclosingScrollView?.contentView {
            let v = visibleRect, edge: CGFloat = 28
            let dy: CGFloat = pt.y < v.minY + edge ? -12 : (pt.y > v.maxY - edge ? 12 : 0)
            if dy != 0 {
                let y = min(max(clip.bounds.origin.y + dy, 0), max(bounds.height - clip.bounds.height, 0))
                clip.scroll(to: NSPoint(x: clip.bounds.origin.x, y: y))
                enclosingScrollView?.reflectScrolledClipView(clip)
            }
        }
        let urls = FileListController.droppedURLs(info)
        fileDrag = !urls.isEmpty
        // on the "Pinned" header, folders get pinned (files are ignored, as in Explorer)
        if let h = rects().firstIndex(where: { $0.contains(pt) }), items[h].pinHeader {
            dropIndex = Self.folders(urls).isEmpty ? nil : h
            return dropIndex == nil ? [] : .link
        }
        dropIndex = index(at: pt).flatMap { dropURL($0) != nil ? $0 : nil }
        // out of an archive: into folders and drives only
        if ArchiveDrag.carries(info) {
            if let i = dropIndex, items[i].kind == .trash || items[i].kind == .tag { dropIndex = nil }
            return dropIndex == nil ? [] : .copy
        }
        guard let i = dropIndex, let dest = dropURL(i), !urls.isEmpty else { return [] }
        if items[i].kind == .trash { return .delete }
        if items[i].kind == .tag { return .link }
        return FileListController.dropKind(info, urls, into: dest) == .copy ? .copy : .move
    }

    // (asked again while the pointer rests, so the edge keeps scrolling)
    override func wantsPeriodicDraggingUpdates() -> Bool { true }
    override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation { dragOperation(sender) }
    override func draggingUpdated(_ sender: NSDraggingInfo) -> NSDragOperation { dragOperation(sender) }
    override func draggingExited(_ sender: NSDraggingInfo?) {
        dropIndex = nil
        fileDrag = false
    }

    override func draggingEnded(_ sender: NSDraggingInfo) {
        dropIndex = nil
        fileDrag = false
    }

    /// While files are dragged over the sidebar, the "Pinned" header says it takes them.
    private var fileDrag = false { didSet { if fileDrag != oldValue { needsDisplay = true } } }

    private static func folders(_ urls: [URL]) -> [URL] {
        urls.filter { (try? $0.resourceValues(forKeys: [.isDirectoryKey, .isPackageKey])).map { $0.isDirectory == true && $0.isPackage != true } ?? false }
    }

    override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        defer {
            dropIndex = nil
            fileDrag = false
        }
        if ArchiveDrag.carries(sender) {
            guard let i = dropIndex, let dest = dropURL(i) else { return false }
            ArchiveDrag.drop(into: dest, window: window)
            return true
        }
        let urls = FileListController.droppedURLs(sender)
        if let i = dropIndex, items[i].pinHeader {
            for d in Self.folders(urls) where !MenuActions.isPinned(d) { MenuActions.setPinned(d, true) }
            return true
        }
        guard let i = dropIndex, let dest = dropURL(i) else { return false }
        if items[i].kind == .tag {
            // dropped on a tag: the files get it
            let name = items[i].title
            for u in urls {
                var tags = (try? u.resourceValues(forKeys: [.tagNamesKey]).tagNames) ?? []
                if !tags.contains(name) { tags.append(name) }
                try? (u as NSURL).setResourceValue(tags, forKey: .tagNamesKey)
            }
            return true
        }
        if items[i].kind == .trash {
            DispatchQueue.global(qos: .userInitiated).async {
                let pairs = (try? FileOps.trash(urls)) ?? []
                DispatchQueue.main.async {
                    MainActor.assumeIsolated { FileUndo.shared.record(.moves(pairs), title: String(localized: "Move to Trash")) }
                }
            }
            return true
        }
        Transfer(FileListController.dropKind(sender, urls, into: dest), urls, into: dest).start(window: window) { _ in }
        return true
    }

    /// The selected item's box, where the lens goes.
    var selectedRect: NSRect? {
        guard hasLens else { return nil }
        let selected = owner?.selectedURL.map(SidebarView.norm)
        return zip(items, rects()).first { $0.0.url.map(SidebarView.norm) == selected && $0.0.kind != .header }?.1
    }

    private func index(at p: NSPoint) -> Int? {
        rects().firstIndex { $0.contains(p) }.flatMap { items[$0].kind == .header ? nil : $0 }
    }

    override func draw(_ dirtyRect: NSRect) {
        let p = Palette.of(self)
        let hot = hoverPoint.flatMap(index(at:))
        let selected = owner?.selectedURL.map(SidebarView.norm)
        for (i, (item, r)) in zip(items, rects()).enumerated() {
            if item.kind == .header {
                if item.pinHeader, fileDrag {
                    if dropIndex == i { Draw.roundedRect(r, radius: Metrics.radiusSmall, fill: p.selection) }
                    Draw.icon("pin", in: NSRect(x: r.minX + 8, y: r.minY + 12, width: 12, height: 16), size: 12, color: p.accent)
                    Draw.text(String(localized: "Drop here to pin"), in: NSRect(x: r.minX + 24, y: r.minY + 12, width: r.width - 32, height: 16),
                              font: Metrics.textXsSemibold, color: p.accent)
                    continue
                }
                // px_2, pt_3, pb_1, text_xs semibold, tertiary
                Draw.text(item.title, in: NSRect(x: r.minX + 8, y: r.minY + 12, width: r.width - 16, height: 16), font: Metrics.textXsSemibold, color: p.textTertiary)
                continue
            }
            // a pin being moved: a line where it will go (after the target moving down, before it moving up)
            if let to = pinTarget, to == i, let from = pinPress?.index, from != to {
                let y = from < to ? r.maxY - 1 : r.minY - 1
                p.accent.setFill()
                NSBezierPath(roundedRect: NSRect(x: r.minX + 4, y: y, width: r.width - 8, height: 2), xRadius: 1, yRadius: 1).fill()
            }
            // the selected item stands on the lens: no fill, no pill
            let isSelected = item.url.map { SidebarView.norm($0) == selected } ?? false
            if dropIndex == i {
                // a drop target: the selection fill with an accent outline
                Draw.roundedRect(r, radius: Metrics.radiusSmall, fill: p.selection)
                p.accent.setStroke()
                let ring = NSBezierPath(roundedRect: r.insetBy(dx: 0.5, dy: 0.5), xRadius: Metrics.radiusSmall, yRadius: Metrics.radiusSmall)
                ring.lineWidth = 1
                ring.stroke()
            } else if isSelected && (!hasLens || !AppSettings.isGlass) {
                Draw.roundedRect(r, radius: Metrics.radiusSmall, fill: p.selection)
                Draw.selectionPill(in: r, accent: p.accent)
            } else if !isSelected && hot == i {
                Draw.roundedRect(r, radius: Metrics.radiusSmall, fill: p.hover)
            }
            // px_2, icon 16, gap_2, text_sm
            let iconColor: NSColor = (item.kind == .home || item.kind == .place || item.kind == .pinned || item.kind == .cloud) ? p.accent : p.textSecondary
            if item.kind == .tag {
                let dot = NSRect(x: r.minX + 8 + 2, y: r.midY - 6, width: 12, height: 12)
                if let c = item.color {
                    c.setFill()
                    NSBezierPath(ovalIn: dot).fill()
                } else {
                    p.textSecondary.setStroke()
                    NSBezierPath(ovalIn: dot.insetBy(dx: 0.5, dy: 0.5)).stroke()
                }
            } else if item.kind == .tree {
                // indented by depth; a chevron before the folders that have folders inside
                let x = r.minX + 4 + CGFloat(item.depth) * 14
                if item.expandable {
                    Draw.icon(item.expanded ? "chevron-down" : "chevron-right", in: NSRect(x: x, y: r.minY, width: 12, height: r.height), size: 12, color: p.textTertiary)
                }
                Draw.icon(item.icon, in: NSRect(x: x + 14, y: r.minY, width: 16, height: r.height), size: 16, color: p.accent)
                Draw.text(item.title, in: NSRect(x: x + 14 + 16 + 8, y: r.minY, width: max(r.maxX - (x + 38) - 4, 0), height: r.height), font: Metrics.textSm, color: p.text)
                continue
            } else {
                Draw.icon(item.icon, in: NSRect(x: r.minX + 8, y: r.minY, width: 16, height: r.height), size: 16, color: iconColor)
            }
            // (an ejectable drive's name and bar make room for its eject button)
            let ejectW: CGFloat = item.ejectable ? 22 : 0
            if item.ejectable {
                let hotEject = hoverPoint.map { ejectRect(i).contains($0) } ?? false
                Draw.icon("eject", in: ejectRect(i), size: 14, color: hotEject ? p.text : p.textTertiary)
            }
            if let used = item.used {
                // the name, a 2 px bar 5 under it, the numbers 2 under that (workspace.rs sidebar drives)
                let x = r.minX + 8 + 16 + 8, w = r.width - 40 - ejectW
                Draw.text(item.title, in: NSRect(x: x, y: r.minY + 6, width: w, height: 20), font: Metrics.textSm, color: p.text)
                let bar = NSRect(x: x, y: r.minY + 6 + 20 + 3, width: w, height: 2)
                Draw.roundedRect(bar, radius: 1, fill: p.pressed)
                Draw.roundedRect(NSRect(x: bar.minX, y: bar.minY, width: bar.width * CGFloat(min(max(used, 0), 1)), height: 2), radius: 1, fill: used > 0.9 ? p.danger : p.accent)
                if AppSettings.sidebarDriveSpace, let space = item.space {
                    Draw.text(space, in: NSRect(x: x, y: bar.maxY + 2, width: w, height: 16), font: Metrics.textXs, color: p.textTertiary)
                }
                continue
            }
            Draw.text(item.title, in: NSRect(x: r.minX + 8 + 16 + 8, y: r.minY, width: r.width - 40 - ejectW, height: r.height), font: Metrics.textSm, color: p.text)
        }
    }

    /// Where an ejectable drive's eject button is: at the end of its row, centred on the name.
    private func ejectRect(_ i: Int) -> NSRect {
        let r = rects()[i]
        let midY = items[i].used != nil ? r.minY + 6 + 10 : r.midY
        return NSRect(x: r.maxX - 8 - 16, y: midY - 8, width: 16, height: 16)
    }

    /// A middle click on a place opens it in a new tab (issue 325).
    override func otherMouseUp(with event: NSEvent) {
        guard event.buttonNumber == 2, let i = index(at: convert(event.locationInWindow, from: nil)), let url = items[i].url else { return }
        owner?.onOpenInNewTab?(url)
    }

    // MARK: pinned folders reordered by dragging one onto another (workspace.rs `move_pin`)

    /// Where the pointer went down on a pinned folder, and the pin it is over once it moved.
    private var pinPress: (index: Int, at: NSPoint)?
    override var mouseDownCanMoveWindow: Bool { false }
    private var pinTarget: Int? { didSet { if pinTarget != oldValue { needsDisplay = true } } }

    override func mouseDown(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        pinPress = index(at: p).flatMap { items[$0].kind == .pinned ? ($0, p) : nil }
        pinTarget = nil
    }

    override func mouseDragged(with event: NSEvent) {
        guard let press = pinPress else { return }
        let p = convert(event.locationInWindow, from: nil)
        guard pinTarget != nil || hypot(p.x - press.at.x, p.y - press.at.y) > 4 else { return }
        autoscroll(with: event)
        // the nearest pin up or down the list, so the ends are easy to reach
        let pins = items.indices.filter { items[$0].kind == .pinned }
        let r = rects()
        pinTarget = pins.min { abs(r[$0].midY - p.y) < abs(r[$1].midY - p.y) } ?? press.index
    }

    override func mouseUp(with event: NSEvent) {
        defer { pinPress = nil; pinTarget = nil }
        if let press = pinPress, let to = pinTarget {
            if to != press.index, let from = items[press.index].url, let onto = items[to].url { Pins.move(from, onto: onto) }
            return
        }
        let p = convert(event.locationInWindow, from: nil)
        guard let i = index(at: p) else { return }
        if items[i].ejectable, let url = items[i].url, ejectRect(i).insetBy(dx: -4, dy: -4).contains(p) {
            owner?.onEject?(url)
            return
        }
        // the tree's chevron opens and closes; the rest of the row goes there
        if items[i].kind == .tree, items[i].expandable, chevronRect(i).insetBy(dx: -4, dy: -6).contains(p) {
            owner?.toggle(items[i])
            return
        }
        owner?.clicked(items[i])
    }

    private func chevronRect(_ i: Int) -> NSRect {
        let r = rects()[i]
        return NSRect(x: r.minX + 4 + CGFloat(items[i].depth) * 14, y: r.midY - 6, width: 12, height: 12)
    }

    /// A place that is a folder (pinned, a drive, Applications, Library) gets the Windows app's
    /// sidebar menu (workspace.rs): open here / in a new tab / in a new window, pin or unpin,
    /// copy the path, Terminal; a drive that can be ejected also offers Eject. Home, Trash and
    /// Settings have none, as on Windows.
    override func menu(for event: NSEvent) -> NSMenu? {
        guard let i = index(at: convert(event.locationInWindow, from: nil)), let url = items[i].url, url.isFileURL,
            items[i].kind != .trash, let owner
        else { return nil }
        let item = items[i]
        let b = owner.folderMenu(url, pinnable: item.kind != .drive) { owner.clicked(item) }
        // a cloud folder, a drive, Applications or Library can be hidden on its own (issue 141)
        if [.cloud, .drive, .place].contains(item.kind) {
            b.separator()
            b.add(String(localized: "Hide this place"), "eye-off") { AppSettings.hiddenPlaces.append(url.standardizedFileURL.path) }
        }
        if item.kind == .drive {
            if item.ejectable {
                b.separator()
                b.add(String(localized: "Eject"), "eject") { owner.onEject?(url) }
            }
        }
        return b.done()
    }
}

/// The pinned folders, kept in the user defaults. The first run pins the usual places.
@MainActor
enum Pins {
    private static let key = "pinned"

    static func load() -> [URL] {
        if let paths = UserDefaults.standard.stringArray(forKey: key) {
            return paths.map { URL(fileURLWithPath: $0) }
        }
        let fm = FileManager.default
        let dirs: [FileManager.SearchPathDirectory] = [.desktopDirectory, .downloadsDirectory, .documentDirectory, .picturesDirectory, .musicDirectory, .moviesDirectory]
        return dirs.compactMap { fm.urls(for: $0, in: .userDomainMask).first }.filter { fm.fileExists(atPath: $0.path) }
    }

    static func save(_ urls: [URL]) {
        UserDefaults.standard.set(urls.map(\.path), forKey: key)
    }

    /// `from` takes the place of `onto` (by path: the drawn list may be from before).
    static func move(_ from: URL, onto: URL) {
        var list = load()
        guard let a = list.firstIndex(where: { $0.standardizedFileURL == from.standardizedFileURL }),
            let b = list.firstIndex(where: { $0.standardizedFileURL == onto.standardizedFileURL }), a != b
        else { return }
        list.insert(list.remove(at: a), at: b)
        save(list)
        NotificationCenter.default.post(name: .rfPinsChanged, object: nil)
    }
}

/// The 6 px handle on the sidebar's right edge.
@MainActor
/// The gap between the two panes of a dual pane: dragged, it moves the split (workspace.rs,
/// Windows issue 284); a double click puts it back in the middle.
final class PaneDivider: FlippedView {
    /// The pointer's x in the superview's coordinates while dragging; nil: back to the middle.
    var onDrag: ((CGFloat?) -> Void)?

    override var mouseDownCanMoveWindow: Bool { false }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .resizeLeftRight) }

    override func mouseDown(with event: NSEvent) {
        if event.clickCount == 2 { onDrag?(nil) }
    }

    override func mouseDragged(with event: NSEvent) {
        guard let sv = superview else { return }
        onDrag?(sv.convert(event.locationInWindow, from: nil).x)
    }
}

final class SidebarResizeHandle: FlippedView {
    var onDrag: ((CGFloat) -> Void)?
    private var start: (x: CGFloat, width: CGFloat)?
    var currentWidth: () -> CGFloat = { Metrics.sidebarWidth }

    override var mouseDownCanMoveWindow: Bool { false }

    override func resetCursorRects() { addCursorRect(bounds, cursor: .resizeLeftRight) }

    override func mouseDown(with event: NSEvent) { start = (event.locationInWindow.x, currentWidth()) }

    override func mouseDragged(with event: NSEvent) {
        guard let start else { return }
        onDrag?(min(max(start.width + event.locationInWindow.x - start.x, Metrics.sidebarMin), Metrics.sidebarMax))
    }

    override func mouseUp(with event: NSEvent) { start = nil }
}
