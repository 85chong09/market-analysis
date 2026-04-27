import sys
import json
import pandas as pd
from datetime import datetime, timedelta
from typing import Optional, List, Dict, Any
from contextlib import redirect_stdout, redirect_stderr
import os

INTERVAL_MAP = {
    '1min': {'akshare': '1', 'baostock': '1', 'ashare': '1m'},
    '5min': {'akshare': '5', 'baostock': '5', 'ashare': '5m'},
    '15min': {'akshare': '15', 'baostock': '15', 'ashare': '15m'},
    '30min': {'akshare': '30', 'baostock': '30', 'ashare': '30m'},
    '1h': {'akshare': '60', 'baostock': '60', 'ashare': '60m'},
    '1d': {'akshare': 'daily', 'baostock': 'd', 'ashare': '1d'},
}

def suppress_baostock_output(func):
    def wrapper(*args, **kwargs):
        with open(os.devnull, 'w') as devnull:
            with redirect_stdout(devnull):
                with redirect_stderr(devnull):
                    return func(*args, **kwargs)
    return wrapper

class DataDownloader:
    def __init__(self, datasource: str = 'akshare'):
        self.datasource = datasource
        self.bs_logged_in = False
    
    def _format_symbol(self, symbol: str, market: str = 'china') -> str:
        if market == 'china':
            symbol = symbol.strip().upper()
            if symbol.startswith('SH') or symbol.startswith('SZ'):
                return symbol.lower()
            if len(symbol) == 6:
                if (symbol.startswith('6') or 
                    symbol.startswith('5') or 
                    symbol.startswith('688') or
                    symbol.startswith('11') or
                    symbol.startswith('13')):
                    return f'sh{symbol}'
                else:
                    return f'sz{symbol}'
            if '.' in symbol:
                parts = symbol.split('.')
                if len(parts) >= 2:
                    code = parts[0]
                    exchange = parts[1].upper()
                    if exchange in ['XSHG', 'SH', 'SS']:
                        return f'sh{code}'
                    elif exchange in ['XSHE', 'SZ']:
                        return f'sz{code}'
        return symbol
    
    def _format_baostock_symbol(self, symbol: str) -> str:
        symbol = symbol.strip().lower()
        if symbol.startswith('sh'):
            return f'sh.{symbol[2:]}'
        elif symbol.startswith('sz'):
            return f'sz.{symbol[2:]}'
        elif len(symbol) == 6:
            if (symbol.startswith('6') or 
                symbol.startswith('5') or 
                symbol.startswith('11') or
                symbol.startswith('13')):
                return f'sh.{symbol}'
            else:
                return f'sz.{symbol}'
        elif '.' in symbol:
            return symbol.lower()
        return symbol
    
    def _bs_login(self):
        import baostock as bs
        with open(os.devnull, 'w') as devnull:
            with redirect_stdout(devnull):
                with redirect_stderr(devnull):
                    lg = bs.login()
                    if lg.error_code == '0':
                        self.bs_logged_in = True
                        return True
                    return False
    
    def _bs_logout(self):
        if self.bs_logged_in:
            import baostock as bs
            with open(os.devnull, 'w') as devnull:
                with redirect_stdout(devnull):
                    with redirect_stderr(devnull):
                        bs.logout()
            self.bs_logged_in = False
    
    def test_connection(self) -> Dict[str, Any]:
        try:
            if self.datasource == 'akshare':
                import akshare as ak
                df = ak.stock_zh_a_spot_em()
                if df is not None and len(df) > 0:
                    return {
                        'success': True,
                        'message': f'AkShare 连接成功，获取到 {len(df)} 条 A 股实时行情数据',
                        'count': len(df)
                    }
                else:
                    return {'success': False, 'message': 'AkShare 未获取到数据'}
            
            elif self.datasource == 'baostock':
                import baostock as bs
                
                if not self._bs_login():
                    return {'success': False, 'message': 'Baostock 登录失败'}
                
                rs = bs.query_history_k_data_plus(
                    "sh.000001",
                    "date,code,open,high,low,close,volume",
                    start_date=(datetime.now() - timedelta(days=30)).strftime('%Y-%m-%d'),
                    end_date=datetime.now().strftime('%Y-%m-%d'),
                    frequency="d",
                    adjustflag="3"
                )
                data_list = []
                while (rs.error_code == '0') & rs.next():
                    data_list.append(rs.get_row_data())
                
                self._bs_logout()
                
                return {
                    'success': True,
                    'message': f'Baostock 连接成功，获取到 {len(data_list)} 条上证指数数据',
                    'count': len(data_list)
                }
            
            elif self.datasource == 'ashare':
                import requests
                symbol = 'sh000001'
                url = f'https://hq.sinajs.cn/list={symbol}'
                headers = {'Referer': 'https://finance.sina.com.cn'}
                response = requests.get(url, headers=headers)
                response.encoding = 'gbk'
                if '上证指数' in response.text:
                    return {
                        'success': True,
                        'message': 'Ashare (新浪数据源) 连接成功，获取到上证指数数据',
                        'count': 1
                    }
                else:
                    return {'success': False, 'message': 'Ashare 未获取到数据'}
            
            return {'success': False, 'message': f'未知数据源类型: {self.datasource}'}
        
        except Exception as e:
            import traceback
            return {'success': False, 'message': f'{self.datasource} 测试失败: {str(e)}', 'traceback': traceback.format_exc()}
        finally:
            self._bs_logout()
    
    def download_klines(
        self,
        symbol: str,
        interval: str = '1d',
        start_date: Optional[str] = None,
        end_date: Optional[str] = None,
        count: int = 500
    ) -> Dict[str, Any]:
        try:
            formatted_symbol = self._format_symbol(symbol)
            
            if end_date is None:
                end_date = datetime.now().strftime('%Y-%m-%d')
            if start_date is None:
                if interval == '1d':
                    start_date = (datetime.now() - timedelta(days=730)).strftime('%Y-%m-%d')
                elif interval in ['1h', '60min']:
                    start_date = (datetime.now() - timedelta(days=60)).strftime('%Y-%m-%d')
                else:
                    start_date = (datetime.now() - timedelta(days=30)).strftime('%Y-%m-%d')
            
            if self.datasource == 'akshare':
                return self._download_akshare(formatted_symbol, interval, start_date, end_date, count)
            elif self.datasource == 'baostock':
                return self._download_baostock(formatted_symbol, interval, start_date, end_date)
            elif self.datasource == 'ashare':
                return self._download_ashare(formatted_symbol, interval, count)
            else:
                return {'success': False, 'message': f'未知数据源类型: {self.datasource}'}
        
        except Exception as e:
            import traceback
            return {'success': False, 'message': f'下载数据失败: {str(e)}', 'traceback': traceback.format_exc()}
        finally:
            self._bs_logout()
    
    def _download_akshare(
        self,
        symbol: str,
        interval: str,
        start_date: str,
        end_date: str,
        count: int
    ) -> Dict[str, Any]:
        import akshare as ak
        
        try:
            code = symbol[2:] if len(symbol) > 2 else symbol
            
            if interval == '1d':
                df = ak.stock_zh_a_hist(
                    symbol=code,
                    period='daily',
                    start_date=start_date.replace('-', ''),
                    end_date=end_date.replace('-', ''),
                    adjust='qfq'
                )
            else:
                ak_interval = INTERVAL_MAP.get(interval, {}).get('akshare', '1')
                df = ak.stock_zh_a_hist_min_em(
                    symbol=code,
                    period=ak_interval,
                    adjust='qfq'
                )
                if df is not None and len(df) > 0:
                    if '时间' in df.columns:
                        df = df.rename(columns={
                            '时间': '日期',
                        })
            
            if df is None or len(df) == 0:
                return {'success': False, 'message': f'未获取到 {symbol} 的 {interval} 数据'}
            
            result = self._normalize_dataframe(df, symbol, interval)
            
            return {
                'success': True,
                'message': f'成功获取 {len(result["data"])} 条 {symbol} 的 {interval} K线数据',
                'symbol': symbol,
                'interval': interval,
                'count': len(result['data']),
                'columns': result['columns'],
                'data': result['data']
            }
            
        except Exception as e:
            import traceback
            return {'success': False, 'message': f'AkShare 下载失败: {str(e)}', 'traceback': traceback.format_exc()}
    
    def _download_baostock(
        self,
        symbol: str,
        interval: str,
        start_date: str,
        end_date: str
    ) -> Dict[str, Any]:
        import baostock as bs
        
        bs_symbol = self._format_baostock_symbol(symbol)
        bs_interval = INTERVAL_MAP.get(interval, {}).get('baostock', 'd')
        
        try:
            if not self._bs_login():
                return {'success': False, 'message': 'Baostock 登录失败'}
            
            if bs_interval in ['d', 'w', 'm']:
                fields = "date,code,open,high,low,close,volume,amount,adjustflag"
            else:
                fields = "date,time,code,open,high,low,close,volume,amount,adjustflag"
            
            rs = bs.query_history_k_data_plus(
                bs_symbol,
                fields,
                start_date=start_date,
                end_date=end_date,
                frequency=bs_interval,
                adjustflag="2"
            )
            
            if rs.error_code != '0':
                return {'success': False, 'message': f'Baostock 查询失败: {rs.error_msg}'}
            
            data_list = []
            while (rs.error_code == '0') & rs.next():
                data_list.append(rs.get_row_data())
            
            if not data_list:
                return {'success': False, 'message': f'未获取到 {symbol} 的 {interval} 数据'}
            
            columns = rs.fields if isinstance(rs.fields, list) else (rs.fields.split(',') if isinstance(rs.fields, str) else [])
            df = pd.DataFrame(data_list, columns=columns)
            
            result = self._normalize_baostock_dataframe(df, symbol, interval)
            
            return {
                'success': True,
                'message': f'成功获取 {len(result["data"])} 条 {symbol} 的 {interval} K线数据',
                'symbol': symbol,
                'interval': interval,
                'count': len(result['data']),
                'columns': result['columns'],
                'data': result['data']
            }
            
        except Exception as e:
            import traceback
            return {'success': False, 'message': f'Baostock 下载失败: {str(e)}', 'traceback': traceback.format_exc()}
    
    def _download_ashare(
        self,
        symbol: str,
        interval: str,
        count: int
    ) -> Dict[str, Any]:
        import requests
        import re
        
        try:
            code = symbol
            if code.startswith('sh') or code.startswith('sz'):
                pass
            elif len(code) == 6:
                code = f'sh{code}' if code.startswith('6') or code.startswith('5') else f'sz{code}'
            
            if interval == '1d':
                scale_map = {'1d': 240, '1m': 1, '5m': 5, '15m': 15, '30m': 30, '60m': 60}
                ashare_interval = INTERVAL_MAP.get(interval, {}).get('ashare', '1d')
                scale = scale_map.get(ashare_interval, 240)
                url = f'http://money.finance.sina.com.cn/quotes_service/api/jsonp_v2.php/var=/CN_MarketData.getKLineData?symbol={code}&scale={scale}&ma=no&datalen={count}'
            else:
                scale_map = {'1m': 1, '5m': 5, '15m': 15, '30m': 30, '60m': 60}
                ashare_interval = INTERVAL_MAP.get(interval, {}).get('ashare', '5m')
                scale = scale_map.get(ashare_interval, 5)
                url = f'http://money.finance.sina.com.cn/quotes_service/api/jsonp_v2.php/var=/CN_MarketData.getKLineData?symbol={code}&scale={scale}&ma=no&datalen={count}'
            
            headers = {'Referer': 'https://finance.sina.com.cn'}
            response = requests.get(url, headers=headers)
            response.encoding = 'utf-8'
            
            json_match = re.search(r'\[.*\]', response.text)
            if not json_match:
                return {'success': False, 'message': f'Ashare 解析数据失败: {response.text[:200]}'}
            
            import json
            data = json.loads(json_match.group())
            
            if not data:
                return {'success': False, 'message': f'未获取到 {symbol} 的 {interval} 数据'}
            
            result = self._normalize_ashare_data(data, symbol, interval)
            
            return {
                'success': True,
                'message': f'成功获取 {len(result["data"])} 条 {symbol} 的 {interval} K线数据',
                'symbol': symbol,
                'interval': interval,
                'count': len(result['data']),
                'columns': result['columns'],
                'data': result['data']
            }
            
        except Exception as e:
            import traceback
            return {'success': False, 'message': f'Ashare 下载失败: {str(e)}', 'traceback': traceback.format_exc()}
    
    def _normalize_dataframe(self, df: pd.DataFrame, symbol: str, interval: str) -> Dict[str, Any]:
        column_mappings = {
            '日期': 'timestamp',
            '时间': 'timestamp',
            '开盘': 'open',
            '收盘': 'close',
            '最高': 'high',
            '最低': 'low',
            '成交量': 'volume',
            '成交额': 'turnover',
        }
        
        df = df.rename(columns={k: v for k, v in column_mappings.items() if k in df.columns})
        
        required_columns = ['timestamp', 'open', 'high', 'low', 'close', 'volume']
        for col in required_columns:
            if col not in df.columns:
                df[col] = 0
        
        for col in ['open', 'high', 'low', 'close']:
            if col in df.columns:
                df[col] = pd.to_numeric(df[col], errors='coerce').fillna(0)
        
        if 'volume' in df.columns:
            df['volume'] = pd.to_numeric(df['volume'], errors='coerce').fillna(0).astype('int64')
        
        if 'turnover' in df.columns:
            df['turnover'] = pd.to_numeric(df['turnover'], errors='coerce')
        
        result_data = []
        for _, row in df.iterrows():
            item = {
                'timestamp': str(row.get('timestamp', '')),
                'symbol': symbol,
                'open': float(row.get('open', 0) or 0),
                'high': float(row.get('high', 0) or 0),
                'low': float(row.get('low', 0) or 0),
                'close': float(row.get('close', 0) or 0),
                'volume': int(row.get('volume', 0) or 0),
            }
            if 'turnover' in df.columns and pd.notna(row.get('turnover')):
                item['turnover'] = float(row['turnover'])
            result_data.append(item)
        
        return {
            'columns': ['timestamp', 'symbol', 'open', 'high', 'low', 'close', 'volume', 'turnover'],
            'data': result_data
        }
    
    def _normalize_baostock_dataframe(self, df: pd.DataFrame, symbol: str, interval: str) -> Dict[str, Any]:
        def parse_timestamp(date_str, time_str=None):
            if time_str and time_str and time_str.strip() != '':
                try:
                    if len(time_str) >= 17:
                        ts = time_str[:17]
                        dt = datetime.strptime(ts, '%Y%m%d%H%M%S%f')
                        return dt.strftime('%Y-%m-%d %H:%M:%S')
                    elif len(time_str) >= 14:
                        ts = time_str[:14]
                        dt = datetime.strptime(ts, '%Y%m%d%H%M%S')
                        return dt.strftime('%Y-%m-%d %H:%M:%S')
                except:
                    pass
            return date_str
        
        result_data = []
        for _, row in df.iterrows():
            timestamp = parse_timestamp(
                row.get('date', '') if 'date' in row.index else '',
                row.get('time', '') if 'time' in row.index else None
            )
            item = {
                'timestamp': timestamp,
                'symbol': symbol,
                'open': float(row.get('open', 0) or 0),
                'high': float(row.get('high', 0) or 0),
                'low': float(row.get('low', 0) or 0),
                'close': float(row.get('close', 0) or 0),
                'volume': int(float(row.get('volume', 0) or 0)),
            }
            if 'amount' in row.index and pd.notna(row.get('amount')):
                item['turnover'] = float(row['amount'])
            result_data.append(item)
        
        return {
            'columns': ['timestamp', 'symbol', 'open', 'high', 'low', 'close', 'volume', 'turnover'],
            'data': result_data
        }
    
    def _normalize_ashare_data(self, data: List[Dict], symbol: str, interval: str) -> Dict[str, Any]:
        result_data = []
        for item in data:
            result_item = {
                'timestamp': item.get('day', item.get('date', '')),
                'symbol': symbol,
                'open': float(item.get('open', 0) or 0),
                'high': float(item.get('high', 0) or 0),
                'low': float(item.get('low', 0) or 0),
                'close': float(item.get('close', 0) or 0),
                'volume': int(float(item.get('volume', 0) or 0)),
            }
            result_data.append(result_item)
        
        return {
            'columns': ['timestamp', 'symbol', 'open', 'high', 'low', 'close', 'volume'],
            'data': result_data
        }


def main():
    if len(sys.argv) < 2:
        print(json.dumps({'success': False, 'message': '缺少操作参数'}, ensure_ascii=False))
        return
    
    action = sys.argv[1]
    
    try:
        if action == 'test':
            datasource = sys.argv[2] if len(sys.argv) > 2 else 'akshare'
            downloader = DataDownloader(datasource)
            result = downloader.test_connection()
            print(json.dumps(result, ensure_ascii=False))
        
        elif action == 'download':
            datasource = sys.argv[2] if len(sys.argv) > 2 else 'akshare'
            symbol = sys.argv[3] if len(sys.argv) > 3 else '600519'
            interval = sys.argv[4] if len(sys.argv) > 4 else '1d'
            start_date = sys.argv[5] if len(sys.argv) > 5 else None
            end_date = sys.argv[6] if len(sys.argv) > 6 else None
            count = int(sys.argv[7]) if len(sys.argv) > 7 else 500
            
            if start_date == '':
                start_date = None
            if end_date == '':
                end_date = None
            
            downloader = DataDownloader(datasource)
            result = downloader.download_klines(
                symbol=symbol,
                interval=interval,
                start_date=start_date,
                end_date=end_date,
                count=count
            )
            
            print(json.dumps(result, ensure_ascii=False))
        
        else:
            print(json.dumps({'success': False, 'message': f'未知操作: {action}'}, ensure_ascii=False))
    
    except Exception as e:
        import traceback
        print(json.dumps({
            'success': False,
            'message': str(e),
            'traceback': traceback.format_exc()
        }, ensure_ascii=False))


if __name__ == '__main__':
    main()
