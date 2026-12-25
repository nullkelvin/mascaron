using System;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Mascaron.Wpf
{
    /// <summary>A WPF element that shows a face and keeps it moving: &lt;m:MascaronFace Source="ana.masc" /&gt;</summary>
    public class MascaronFace : FrameworkElement
    {
        public static readonly DependencyProperty SourceProperty = DependencyProperty.Register(nameof(Source), typeof(string), typeof(MascaronFace), new PropertyMetadata(null, (d, e) => ((MascaronFace)d).Player = e.NewValue is string path ? new Player(Face.Load(path)) : null));
        private WriteableBitmap image;
        private int[] pixels;
        private TimeSpan last;

        /// <summary>The .masc file.</summary>
        public string Source { get => (string)GetValue(SourceProperty); set => SetValue(SourceProperty, value); }
        /// <summary>Tell it what to do: Express("smile"), Mime("Hello!", "en"), Enter("rain") ...</summary>
        public Player Player { get; set; }

        public MascaronFace()
        {
            Loaded += (s, e) => { last = default; CompositionTarget.Rendering += Tick; };
            Unloaded += (s, e) => CompositionTarget.Rendering -= Tick;
        }

        private void Tick(object sender, EventArgs e)
        {
            var now = ((RenderingEventArgs)e).RenderingTime;
            if (Player == null || now == last || !IsVisible || ActualWidth < 1 || ActualHeight < 1) return;
            Player.Step(last == default ? 0.016 : Math.Min(0.05, (now - last).TotalSeconds));
            last = now;
            var scale = VisualTreeHelper.GetDpi(this);
            int w = (int)(ActualWidth * scale.DpiScaleX), h = (int)(ActualHeight * scale.DpiScaleY);
            if (image == null || image.PixelWidth != w || image.PixelHeight != h) { image = new WriteableBitmap(w, h, 96, 96, PixelFormats.Pbgra32, null); pixels = new int[w * h]; InvalidateVisual(); }
            Player.Paint(w, h, pixels);
            image.WritePixels(new Int32Rect(0, 0, w, h), pixels, w * 4, 0);
        }

        protected override void OnRender(DrawingContext c) { if (image != null) c.DrawImage(image, new Rect(RenderSize)); }
    }
}
