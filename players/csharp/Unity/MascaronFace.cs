using Mascaron;
using UnityEngine;
using UnityEngine.UI;

/// <summary>Shows a face on a RawImage. Copy the files of the Mascaron folder next to this one, and put the .masc file in Assets as ana.masc.bytes.</summary>
[RequireComponent(typeof(RawImage))]
public class MascaronFace : MonoBehaviour
{
    public TextAsset masc;
    public int size = 600;
    /// <summary>Tell it what to do: Express("smile"), Mime("Hello!", "en"), Enter("rain") ...</summary>
    public Player Player { get; private set; }
    private Texture2D texture;
    private int[] pixels;

    private void Awake()
    {
        Player = new Player(Face.Read(masc.bytes));
        texture = new Texture2D(size, size, TextureFormat.BGRA32, false);
        pixels = new int[size * size];
        var image = GetComponent<RawImage>();
        image.texture = texture;
        image.uvRect = new Rect(0, 1, 1, -1);   // Unity counts rows from the bottom
    }

    private void Update()
    {
        Player.Step(Mathf.Min(0.05f, Time.deltaTime));
        Player.Paint(size, size, pixels);
        texture.SetPixelData(pixels, 0);
        texture.Apply(false);
    }

    private void OnDestroy() { Destroy(texture); }
}
