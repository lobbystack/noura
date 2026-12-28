import SwiftUI
import XCTest
@testable import Noura

/// The question about a file that may hold text from a restricted folder, and
/// the alert that gives back text that wasn't saved.
@MainActor
final class HeldVersionTests: XCTestCase {
    private let copies: [(line: String, choices: [String])] = [
        (
            "Team/Notes/Pay.md may contain something from a restricted folder. If it syncs, people outside that folder can read it.",
            ["Move to Trash", "Sync anyway"]
        ),
        (
            "Team/Notes/Pay.md contient peut-être des éléments d\u{2019}un dossier restreint. Si vous synchronisez ce fichier, des personnes sans accès à ce dossier pourront le lire.",
            ["Mettre à la corbeille", "Synchroniser quand même"]
        ),
        (
            "Team/Notes/Pay.md puede tener contenido de una carpeta restringida. Si lo sincronizas, podrán leerlo personas sin acceso a esa carpeta.",
            ["Mover a la papelera", "Sincronizar de todos modos"]
        )
    ]

    private func row(_ line: String, _ labels: [String]) -> some View {
        let kinds: [HeldChoiceOption] = labels.count == 2 ? [.keepLive, .keepMine] : [.keepLive, .keepMine, .keepBoth]
        let held = SyncHeldView(
            rid: "1",
            path: "Team/Notes/Pay.md",
            copy: labels.count == 2,
            line: line,
            choices: zip(labels, kinds).map { SyncHeldChoiceView(label: $0, choice: $1) },
            shown: "mark"
        )
        return HeldVersionRow(held: held) { _ in }
    }

    /// A held copy's choices are destructive, and Sync anyway asks first with
    /// the restriction line.
    func testAHeldCopyWarnsBeforeSharingAndBothChoicesAreDestructive() {
        XCTAssertTrue(HeldVersionRow.isDestructive(.keepLive, copy: true))
        XCTAssertTrue(HeldVersionRow.isDestructive(.keepMine, copy: true))
        XCTAssertTrue(HeldVersionRow.confirms(.keepMine, copy: true))
        XCTAssertFalse(HeldVersionRow.confirms(.keepLive, copy: true))
        XCTAssertFalse(HeldVersionRow.isDestructive(.keepLive, copy: false))
        XCTAssertFalse(HeldVersionRow.isDestructive(.keepMine, copy: false))
        XCTAssertFalse(HeldVersionRow.confirms(.keepMine, copy: false))
        XCTAssertEqual(L10n.tr("Sync anyway?", lang: .fr), "Synchroniser quand même ?")
        XCTAssertEqual(L10n.tr("Sync anyway?", lang: .es), "¿Sincronizar de todos modos?")
    }

    /// The whole question shows, also where the list is short of room.
    func testTheWholeQuestionShows() {
        for (line, labels) in copies {
            let row = row(line, labels).frame(width: 288)
            let whole = UIHostingController(rootView: row).sizeThatFits(in: CGSize(width: 288, height: 2_000))
            let tight = UIHostingController(rootView: row).sizeThatFits(in: CGSize(width: 288, height: 60))
            XCTAssertEqual(tight.height, whole.height, accuracy: 1, line)
        }
    }

    /// Every button keeps its whole label, also on the narrowest iPhone.
    func testTheButtonsFitANarrowIPhone() {
        var rows = copies
        rows.append(("Pay.md diffère de la version synchronisée :", ["Garder synchronisée", "Garder locale", "Garder les deux"]))
        // An iPhone SE, less the margins of the list.
        for width in [288.0, 361.0] {
            for (line, labels) in rows {
                let host = UIHostingController(rootView: row(line, labels))
                let size = host.sizeThatFits(in: CGSize(width: width, height: 2_000))
                XCTAssertLessThanOrEqual(size.width, width, "\(labels) at \(width)")
            }
        }
        for scheme in [ColorScheme.light, .dark] {
            let list = VStack(alignment: .leading, spacing: 16) {
                ForEach(rows.indices, id: \.self) { index in self.row(rows[index].0, rows[index].1) }
            }
            .padding()
            .frame(width: 320)
            .background(Color(uiColor: .systemBackground))
            .environment(\.colorScheme, scheme)
            let renderer = ImageRenderer(content: list)
            renderer.scale = 2
            guard let image = renderer.uiImage else { return XCTFail("no picture") }
            let attachment = XCTAttachment(image: image)
            attachment.name = "held-versions-\(scheme)"
            attachment.lifetime = .keepAlways
            add(attachment)
        }
    }

    /// The alert says what the kernel said and offers the text back.
    func testUnsavedTextComesWithAButtonToCopyIt() {
        let notice = KernelNotice(
            title: "Votre texte n'a pas été enregistré",
            message: "Modifié ailleurs.",
            copy: .init(label: "Copier le texte", text: "Appeler Sam")
        )
        let alert = ProblemAlert.alert(for: notice)
        XCTAssertEqual(alert.title, notice.title)
        XCTAssertEqual(alert.message, notice.message)
        XCTAssertEqual(alert.actions.map(\.title), ["Copier le texte", L10n.tr("Discard")])
        XCTAssertEqual(alert.preferredAction?.title, "Copier le texte")
        XCTAssertEqual(alert.actions.last?.style, .destructive)

        let plain = ProblemAlert.alert(for: KernelNotice(title: "That didn't work", message: ""))
        XCTAssertNil(plain.message)
        XCTAssertEqual(plain.actions.map(\.title), [L10n.tr("OK")])
    }
}
