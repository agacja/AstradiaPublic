import { useEffect, useLayoutEffect, useRef, useState, memo } from 'react';
import { reconnectDelay } from '../utils/reconnect-delay';
import { createChart, ColorType, CrosshairMode, CandlestickSeries, HistogramSeries, AreaSeries, LineStyle } from 'lightweight-charts';
import type { IChartApi, ISeriesApi, CandlestickData, Time, HistogramData } from 'lightweight-charts';
import { CHART_COLORS } from './HyperliquidChart';
import type { PriceChartVariant } from './HyperliquidChart';
import { AssetLogo, cn, Delta, Segmented, Skeleton, StateLabel, type SegmentOption } from '../redesign/ui';

interface RealTimeChartProps {
  symbol: string;
  height?: number;
  interval?: '1m' | '5m' | '15m' | '1h' | '4h' | '1d';
  /** Display name for the head ("Bitcoin"). Defaults to SYMBOL/USDT. */
  label?: string;
  /** 'area' (default) = a line over a flat tint (the price card); 'candles' = OHLC candlesticks. */
  variant?: PriceChartVariant;
  /** Render without the surrounding card (the parent supplies the surface). */
  bare?: boolean;
}

// Symbol mapping for Binance
const BINANCE_SYMBOL_MAP: Record<string, string> = {
  BTC: 'btcusdt',
  ETH: 'ethusdt',
  ZEC: 'zecusdt',
  LTC: 'ltcusdt',
  DOGE: 'dogeusdt',
  XRP: 'xrpusdt',
  ADA: 'adausdt',
  SOL: 'solusdt',
  DOT: 'dotusdt',
  LINK: 'linkusdt',
  AVAX: 'avaxusdt',
};

// Interval mapping for Binance API
const INTERVAL_MAP: Record<string, string> = {
  '1m': '1m',
  '5m': '5m',
  '15m': '15m',
  '1h': '1h',
  '4h': '4h',
  '1d': '1d',
};

const INTERVALS = ['1m', '5m', '15m', '1h', '4h', '1d'] as const;
type Interval = (typeof INTERVALS)[number];
const INTERVAL_OPTIONS: SegmentOption<Interval>[] = INTERVALS.map((value) => ({ value, label: value }));
const VIEW_OPTIONS: SegmentOption<PriceChartVariant>[] = [
  { value: 'area', label: 'Line' },
  { value: 'candles', label: 'Candles' },
];

/** One run of the chart effect for a given symbol + interval. */
type ChartSession = { live: boolean; failedAttempts: number };

type Tone = 'light' | 'night';
/** The vellum palette, or the night one for a chart that sits on a night panel. */
const paletteFor = (tone: Tone) => (tone === 'night' ? { ...CHART_COLORS, ...CHART_COLORS.night } : CHART_COLORS);

function RealTimeChartComponent({ symbol, height = 400, interval = '1m', label, variant = 'area', bare = false }: RealTimeChartProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const chartContainerRef = useRef<HTMLDivElement>(null);
  const chartRef = useRef<IChartApi | null>(null);
  const candleSeriesRef = useRef<ISeriesApi<'Candlestick'> | ISeriesApi<'Area'> | null>(null);
  const volumeSeriesRef = useRef<ISeriesApi<'Histogram'> | null>(null);
  const wsRef = useRef<WebSocket | null>(null);
  const reconnectTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const paletteRef = useRef(paletteFor('light'));

  const [currentPrice, setCurrentPrice] = useState<number | null>(null);
  const [priceChange, setPriceChange] = useState<number>(0);
  const [isConnected, setIsConnected] = useState(false);
  const [selectedInterval, setSelectedInterval] = useState(interval);
  // True once this selection's history is on the canvas; until then a skeleton holds its place.
  const [hasHistory, setHasHistory] = useState(false);
  const [tone, setTone] = useState<Tone>('light');

  const binanceSymbol = BINANCE_SYMBOL_MAP[symbol.toUpperCase()] || `${symbol.toLowerCase()}usdt`;
  // A page chart (bare) lets the member switch between the line and candles;
  // the prop sets the view it opens with.
  const [shownVariant, setShownVariant] = useState<PriceChartVariant>(variant);
  useEffect(() => setShownVariant(variant), [variant]);
  const isArea = shownVariant === 'area';

  // A chart placed on a night panel takes the night palette; nothing to pass.
  useLayoutEffect(() => {
    setTone(rootRef.current?.closest('.rd-night') ? 'night' : 'light');
  }, []);

  // Push candle data into whichever price series is mounted (area = close line).
  const setPriceData = (candles: CandlestickData<Time>[]) => {
    const s = candleSeriesRef.current;
    if (!s) return;
    if (isArea) (s as ISeriesApi<'Area'>).setData(candles.map(c => ({ time: c.time, value: c.close })));
    else (s as ISeriesApi<'Candlestick'>).setData(candles);
  };
  const updatePrice = (candle: CandlestickData<Time>) => {
    const s = candleSeriesRef.current;
    if (!s) return;
    if (isArea) (s as ISeriesApi<'Area'>).update({ time: candle.time, value: candle.close });
    else (s as ISeriesApi<'Candlestick'>).update(candle);
  };

  useEffect(() => {
    if (!chartContainerRef.current) return;

    const palette = paletteFor(chartContainerRef.current.closest('.rd-night') ? 'night' : 'light');
    paletteRef.current = palette;
    setHasHistory(false);

    const chart = createChart(chartContainerRef.current, {
      autoSize: true,
      layout: {
        background: { type: ColorType.Solid, color: palette.background },
        textColor: palette.text,
        fontFamily: palette.fontFamily,
        fontSize: 12,
      },
      grid: {
        vertLines: { visible: false },
        horzLines: { color: palette.gridLines },
      },
      crosshair: {
        mode: CrosshairMode.Normal,
        vertLine: { color: palette.crosshair, width: 1, style: LineStyle.Dashed, labelBackgroundColor: palette.crosshairLabel },
        horzLine: { color: palette.crosshair, width: 1, style: LineStyle.Dashed, labelBackgroundColor: palette.crosshairLabel },
      },
      rightPriceScale: {
        borderVisible: false,
        scaleMargins: {
          top: 0.08,
          bottom: 0.25, // More space for volume
        },
      },
      timeScale: {
        borderVisible: false,
        timeVisible: true,
        secondsVisible: selectedInterval === '1m',
      },
      // A bare chart sits inside a page's panel: the page keeps the mouse wheel
      // and vertical swipes, so scrolling never gets caught on the chart. Drag
      // and pinch still pan and zoom it; a framed chart (the trading desk) keeps the wheel.
      handleScroll: bare ? { mouseWheel: false, pressedMouseMove: true, horzTouchDrag: true, vertTouchDrag: false } : true,
      handleScale: bare ? { mouseWheel: false, pinch: true, axisPressedMouseMove: true, axisDoubleClickReset: true } : true,
      width: chartContainerRef.current.clientWidth,
      height: height,
    });

    chartRef.current = chart;

    // Price series: a line over a flat tint, or candlesticks (hollow gold up, solid rose down)
    if (isArea) {
      const areaSeries = chart.addSeries(AreaSeries, {
        lineColor: palette.areaLine,
        topColor: palette.areaTop,
        bottomColor: palette.areaBottom,
        lineWidth: 2,
        priceLineColor: palette.areaLine,
        crosshairMarkerBackgroundColor: palette.areaLine,
        crosshairMarkerBorderColor: palette.areaLine,
      });
      candleSeriesRef.current = areaSeries as ISeriesApi<'Area'>;
    } else {
      const candleSeries = chart.addSeries(CandlestickSeries, {
        upColor: 'rgba(0, 0, 0, 0)',
        downColor: palette.downColor,
        borderUpColor: palette.upColor,
        borderDownColor: palette.downColor,
        wickUpColor: palette.upColor,
        wickDownColor: palette.downColor,
      });
      candleSeriesRef.current = candleSeries as ISeriesApi<'Candlestick'>;
    }

    const volumeSeries = chart.addSeries(HistogramSeries, {
      color: palette.volumeUp,
      priceFormat: {
        type: 'volume',
      },
      priceScaleId: '',
      // Volume is context under the price: no label of its own on the price scale.
      lastValueVisible: false,
      priceLineVisible: false,
    });
    volumeSeries.priceScale().applyOptions({
      scaleMargins: {
        top: 0.75, // Volume takes up bottom 25% of chart
        bottom: 0,
      },
    });
    volumeSeriesRef.current = volumeSeries as ISeriesApi<'Histogram'>;

    // Everything this run starts (history request, socket, reconnect timer)
    // belongs to this symbol + interval. `live` goes false on cleanup, so a
    // slow response or a late timer from the previous selection can never
    // write into the chart that replaced it.
    const session: ChartSession = { live: true, failedAttempts: 0 };

    // Fetch initial historical data
    fetchHistoricalData(session);

    // Connect to WebSocket
    connectWebSocket(session);

    // The chart follows its container's size itself (autoSize).
    return () => {
      session.live = false;
      closeSocket();
      // Null the refs BEFORE remove() so late messages/frames see them gone
      candleSeriesRef.current = null;
      volumeSeriesRef.current = null;
      if (chartRef.current) {
        chartRef.current.remove();
        chartRef.current = null;
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [binanceSymbol, selectedInterval, height, isArea, bare]);

  // Cancel a pending reconnect and drop the socket without letting it call back.
  const closeSocket = () => {
    if (reconnectTimerRef.current) {
      clearTimeout(reconnectTimerRef.current);
      reconnectTimerRef.current = null;
    }
    const ws = wsRef.current;
    if (!ws) return;
    // Detach ALL handlers before closing: a no-arg close() yields close
    // code 1005, so the `code !== 1000` reconnect check passes and a
    // stale onclose resurrects the socket 3s after unmount — every tick
    // then calls update() on the disposed chart ("Object is disposed").
    ws.onopen = null;
    ws.onmessage = null;
    ws.onerror = null;
    ws.onclose = null;
    ws.close();
    wsRef.current = null;
  };

  const fetchHistoricalData = async (session: ChartSession) => {
    try {
      const response = await fetch(
        `https://api.binance.com/api/v3/klines?symbol=${binanceSymbol.toUpperCase()}&interval=${INTERVAL_MAP[selectedInterval]}&limit=500`
      );
      const data = await response.json();

      // The selection changed while this was in flight: the series refs now
      // point at the NEW chart, and these candles are for the old one.
      if (!session.live) return;
      if (!candleSeriesRef.current || !volumeSeriesRef.current) return;
      // A symbol the source does not list answers with an error object, not a
      // list of candles: there is no history to draw.
      if (!Array.isArray(data)) return;

      const candles: CandlestickData<Time>[] = data.map((d: (string | number)[]) => ({
        time: (Number(d[0]) / 1000) as Time,
        open: parseFloat(String(d[1])),
        high: parseFloat(String(d[2])),
        low: parseFloat(String(d[3])),
        close: parseFloat(String(d[4])),
      }));

      const palette = paletteRef.current;
      const volumes: HistogramData<Time>[] = data.map((d: (string | number)[]) => ({
        time: (Number(d[0]) / 1000) as Time,
        value: parseFloat(String(d[5])),
        color: parseFloat(String(d[4])) >= parseFloat(String(d[1])) ? palette.volumeUp : palette.volumeDown,
      }));

      setPriceData(candles);
      volumeSeriesRef.current.setData(volumes);
      setHasHistory(true);

      // Set initial price
      if (candles.length > 0) {
        const lastCandle = candles[candles.length - 1];
        setCurrentPrice(lastCandle.close);
        if (candles.length > 1) {
          const prevCandle = candles[candles.length - 2];
          setPriceChange(((lastCandle.close - prevCandle.close) / prevCandle.close) * 100);
        }
      }
    } catch (error) {
      if (session.live) console.error('Error fetching historical data:', error);
    }
  };

  const connectWebSocket = (session: ChartSession) => {
    if (!session.live) return;
    // Close existing connection cleanly
    closeSocket();

    const wsUrl = `wss://stream.binance.com:9443/ws/${binanceSymbol}@kline_${INTERVAL_MAP[selectedInterval]}`;

    try {
      const ws = new WebSocket(wsUrl);
      wsRef.current = ws;

      ws.onopen = () => {
        if (!session.live) return;
        session.failedAttempts = 0;
        setIsConnected(true);
      };

      ws.onmessage = (event) => {
        if (!session.live) return;
        try {
          const message = JSON.parse(event.data);

          if (message.k) {
            const kline = message.k;
            const candle: CandlestickData<Time> = {
              time: (kline.t / 1000) as Time,
              open: parseFloat(kline.o),
              high: parseFloat(kline.h),
              low: parseFloat(kline.l),
              close: parseFloat(kline.c),
            };

            updatePrice(candle);

            if (volumeSeriesRef.current) {
              volumeSeriesRef.current.update({
                time: (kline.t / 1000) as Time,
                value: parseFloat(kline.v),
                color: parseFloat(kline.c) >= parseFloat(kline.o) ? paletteRef.current.volumeUp : paletteRef.current.volumeDown,
              });
            }

            setCurrentPrice(parseFloat(kline.c));

            // Calculate price change from open
            const open = parseFloat(kline.o);
            const close = parseFloat(kline.c);
            setPriceChange(((close - open) / open) * 100);
          }
        } catch (e) {
          console.warn('Failed to parse WebSocket message:', e);
        }
      };

      ws.onerror = () => {
        if (!session.live) return;
        // Don't log the error object as it's not useful
        setIsConnected(false);
      };

      ws.onclose = (event) => {
        if (!session.live) return;
        setIsConnected(false);
        // Reconnect if it wasn't a clean close. The timer is tracked so
        // cleanup can cancel it, and it re-checks the session so it can only
        // ever reconnect the selection it was scheduled for.
        if (event.code !== 1000) {
          const wait = reconnectDelay(session.failedAttempts);
          session.failedAttempts += 1;
          reconnectTimerRef.current = setTimeout(() => {
            reconnectTimerRef.current = null;
            connectWebSocket(session);
          }, wait);
        }
      };
    } catch (e) {
      console.error('Failed to create WebSocket:', e);
      setIsConnected(false);
    }
  };

  // The chart effect owns the socket: changing the interval re-runs it, and its
  // cleanup closes the old connection with handlers detached. Closing here too
  // fired the old onclose and scheduled a reconnect for the previous interval.
  const handleIntervalChange = (newInterval: string) => {
    setSelectedInterval(newInterval as typeof interval);
  };

  const formatPrice = (price: number) => {
    if (price >= 1000) return price.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    if (price >= 1) return price.toFixed(4);
    return price.toFixed(8);
  };

  const night = tone === 'night';

  return (
    <div
      ref={rootRef}
      className={cn('flex min-w-0 flex-col gap-4 md:gap-5', !bare && 'rounded-[24px] border border-line bg-vellum p-5 md:p-7')}
    >
      {/* Head: what is charted, then the live price */}
      <div className="flex flex-wrap items-end justify-between gap-x-6 gap-y-2">
        <p className={cn('flex min-w-0 items-center gap-2 text-[16px] font-semibold', night ? 'text-night-ink' : 'text-ink')}>
          <AssetLogo symbol={symbol} size={18} className={night ? 'text-night-ink' : 'text-ink-2'} />
          <span className="truncate">{label ?? `${symbol.toUpperCase()}/USDT`}</span>
        </p>
        {currentPrice !== null ? (
          <p className="flex items-baseline gap-3">
            <span className={cn('font-display text-[30px] leading-none tabular-nums md:text-[38px]', night ? 'text-night-ink' : 'text-ink')}>${formatPrice(currentPrice)}</span>
            <Delta value={Math.round(priceChange * 100) / 100} tone={tone} className="text-[15px]" />
          </p>
        ) : (
          <Skeleton tone={tone} className="h-[30px] w-44 md:h-[38px]" />
        )}
      </div>

      {/* The canvas, with a quiet block in its place until the history arrives */}
      <div className="relative">
        <div ref={chartContainerRef} className="w-full" style={{ height }} />
        {!hasHistory && currentPrice === null && <Skeleton tone={tone} className="pointer-events-none absolute inset-0 rounded-[16px]" />}
      </div>

      {/* Interval choice + the stream's state */}
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-3">
        <div className="flex flex-wrap items-center gap-3">
          <Segmented<Interval>
            size="sm"
            tone={tone}
            label="Chart interval"
            options={INTERVAL_OPTIONS}
            value={selectedInterval as Interval}
            onChange={handleIntervalChange}
          />
          {bare && <Segmented<PriceChartVariant> size="sm" tone={tone} label="Chart view" options={VIEW_OPTIONS} value={shownVariant} onChange={setShownVariant} />}
        </div>
        <StateLabel kind={isConnected ? 'live' : 'rest'} tone={tone} className="text-[14px]">
          {isConnected ? 'Live' : 'Connecting'} · Binance
        </StateLabel>
      </div>
    </div>
  );
}

export const RealTimeChart = memo(RealTimeChartComponent);
