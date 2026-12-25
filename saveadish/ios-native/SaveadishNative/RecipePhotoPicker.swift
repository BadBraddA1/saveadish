import PhotosUI
import SwiftUI
import UIKit

enum RecipePhotoData {
    static func jpeg(from image: UIImage, maxDimension: CGFloat = 2000) -> Data? {
        let size = image.size
        let longest = max(size.width, size.height)
        let scaled: UIImage
        if longest > maxDimension, longest > 0 {
            let scale = maxDimension / longest
            let target = CGSize(width: size.width * scale, height: size.height * scale)
            let renderer = UIGraphicsImageRenderer(size: target)
            scaled = renderer.image { _ in
                image.draw(in: CGRect(origin: .zero, size: target))
            }
        } else {
            scaled = image
        }
        return scaled.jpegData(compressionQuality: 0.82)
    }

    static func jpeg(from item: PhotosPickerItem) async -> Data? {
        guard let data = try? await item.loadTransferable(type: Data.self),
              let image = UIImage(data: data)
        else {
            return nil
        }
        return jpeg(from: image)
    }
}

struct CameraPhotoPicker: UIViewControllerRepresentable {
    var onImage: (UIImage) -> Void
    var onCancel: () -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(onImage: onImage, onCancel: onCancel)
    }

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let picker = UIImagePickerController()
        picker.sourceType = UIImagePickerController.isSourceTypeAvailable(.camera) ? .camera : .photoLibrary
        picker.delegate = context.coordinator
        picker.allowsEditing = false
        return picker
    }

    func updateUIViewController(_ uiViewController: UIImagePickerController, context: Context) {}

    final class Coordinator: NSObject, UINavigationControllerDelegate, UIImagePickerControllerDelegate {
        let onImage: (UIImage) -> Void
        let onCancel: () -> Void

        init(onImage: @escaping (UIImage) -> Void, onCancel: @escaping () -> Void) {
            self.onImage = onImage
            self.onCancel = onCancel
        }

        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
            onCancel()
        }

        func imagePickerController(
            _ picker: UIImagePickerController,
            didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
        ) {
            if let image = info[.originalImage] as? UIImage {
                onImage(image)
            } else {
                onCancel()
            }
        }
    }
}

enum RecipePhotoImport {
    @MainActor
    static func photoDraft(jpeg: Data, api: APIClient) async throws -> ImportDraft {
        let job = try await api.startPhotoImport(jpeg: jpeg)
        let deadline = Date().addingTimeInterval(240)
        while Date() < deadline {
            let snapshot = try await api.importJob(id: job.id)
            let status = snapshot.status.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            switch status {
            case "queued", "running":
                try await Task.sleep(nanoseconds: 800_000_000)
            case "failed", "error":
                let message = snapshot.error?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                throw APIClientError.message(message.isEmpty ? "The photo could not be read." : message)
            default:
                if let draft = snapshot.draft, !(draft.photoName ?? "").isEmpty {
                    return draft
                }
                if status == "done" || status == "ready" || status == "review" {
                    throw APIClientError.message("The photo was read, but no picture was saved.")
                }
                try await Task.sleep(nanoseconds: 800_000_000)
            }
        }
        throw APIClientError.message("The photo took too long to read. Try again.")
    }
}
